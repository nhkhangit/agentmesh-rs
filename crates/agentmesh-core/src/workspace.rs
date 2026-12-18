//! Real Business Workspace Store: Persistent CSV Catalog, Vietnamese Presets,
//! Dynamic REST-to-MCP Tool Studio (SSRF-guarded), and BYOK LLM Gateway.

use std::collections::HashSet;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use url::{form_urlencoded, Url};

use crate::adapters::rag::{fold_vietnamese, KnowledgeDoc};
use crate::mcp::protocol::McpToolDef;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    pub sku: String,
    pub name: String,
    pub price_vnd: u64,
    pub stock: u32,
    pub category: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomHttpTool {
    pub name: String,
    pub description: String,
    pub method: String,
    pub url_template: String,
    pub required_scope: String,
    pub requires_approval: bool,
    #[serde(default)]
    pub sample_args: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    #[serde(default)]
    pub api_key: Option<String>,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: "builtin-fast".into(),
            base_url: "".into(),
            model: "grounding-v1".into(),
            api_key: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfigPublic {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub has_api_key: bool,
    pub api_key_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatReply {
    pub reply: String,
    pub mode: String,
    pub pii_redacted: usize,
    pub matched_products: Vec<CatalogItem>,
    pub matched_policies: Vec<String>,
    pub hitl_created: Option<String>,
    pub latency_ms: u64,
}

#[derive(Debug)]
pub struct WorkspaceStore {
    data_dir: Option<PathBuf>,
    catalog: RwLock<Vec<CatalogItem>>,
    custom_tools: RwLock<Vec<CustomHttpTool>>,
    llm_config: RwLock<LlmConfig>,
    http: reqwest::Client,
}

impl WorkspaceStore {
    pub fn new(data_dir: Option<&str>) -> Self {
        let dir = data_dir.map(PathBuf::from);
        if let Some(ref d) = dir {
            let _ = fs::create_dir_all(d);
        }

        let catalog = dir
            .as_ref()
            .and_then(|d| load_json::<Vec<CatalogItem>>(&d.join("catalog.json")))
            .unwrap_or_else(default_fashion_catalog);

        let custom_tools = dir
            .as_ref()
            .and_then(|d| load_json::<Vec<CustomHttpTool>>(&d.join("custom_tools.json")))
            .unwrap_or_default();

        let llm_config = dir
            .as_ref()
            .and_then(|d| load_json::<LlmConfig>(&d.join("llm_config.json")))
            .unwrap_or_default();

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();

        Self {
            data_dir: dir,
            catalog: RwLock::new(catalog),
            custom_tools: RwLock::new(custom_tools),
            llm_config: RwLock::new(llm_config),
            http,
        }
    }

    pub fn data_dir(&self) -> Option<&PathBuf> {
        self.data_dir.as_ref()
    }

    pub fn list_catalog(&self) -> Vec<CatalogItem> {
        self.catalog.read().clone()
    }

    pub fn import_csv(&self, csv: &str) -> MeshResult<usize> {
        let mut parsed = Vec::new();
        for (idx, raw_line) in csv.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split(',').map(str::trim).collect();
            if idx == 0 && cols.first().map(|c| fold_vietnamese(c)) == Some("sku".into()) {
                continue;
            }
            if cols.len() < 3 {
                return Err(MeshError::Validation(format!(
                    "CSV row {} requires at least 3 columns: sku,name,price_vnd[,stock,category,notes]",
                    idx + 1
                )));
            }
            let price_str: String = cols[2].chars().filter(|c| c.is_ascii_digit()).collect();
            let price_vnd = price_str.parse::<u64>().unwrap_or(0);
            let stock = cols
                .get(3)
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(10);
            let category = cols
                .get(4)
                .filter(|s| !s.is_empty())
                .copied()
                .unwrap_or("Chung")
                .to_string();
            let notes = cols
                .get(5..)
                .map(|rest| rest.join(", "))
                .unwrap_or_default();
            parsed.push(CatalogItem {
                sku: cols[0].to_string(),
                name: cols[1].to_string(),
                price_vnd,
                stock,
                category,
                notes,
            });
        }
        if parsed.is_empty() {
            return Err(MeshError::Validation(
                "No valid CSV product rows found".into(),
            ));
        }

        let mut guard = self.catalog.write();
        for item in &parsed {
            if let Some(existing) = guard
                .iter_mut()
                .find(|c| c.sku.eq_ignore_ascii_case(&item.sku))
            {
                *existing = item.clone();
            } else {
                guard.push(item.clone());
            }
        }
        self.persist_json("catalog.json", &*guard);
        Ok(parsed.len())
    }

    pub fn load_preset(
        &self,
        preset: &str,
        tenant_id: &str,
    ) -> (Vec<CatalogItem>, Vec<KnowledgeDoc>) {
        let (items, docs) = match preset {
            "coffee_shop" => (coffee_catalog(), coffee_docs(tenant_id)),
            "b2b_enterprise" => (b2b_catalog(), b2b_docs(tenant_id)),
            _ => (default_fashion_catalog(), fashion_docs(tenant_id)),
        };
        *self.catalog.write() = items.clone();
        self.persist_json("catalog.json", &items);
        self.persist_json("kb_docs.json", &docs);
        (items, docs)
    }

    pub fn search_catalog(&self, query: &str, limit: usize) -> Vec<CatalogItem> {
        let q_fold = fold_vietnamese(query);
        let tokens: HashSet<String> = q_fold
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| s.len() >= 2)
            .map(ToString::to_string)
            .collect();
        let guard = self.catalog.read();
        if tokens.is_empty() {
            return guard.iter().take(limit).cloned().collect();
        }
        let mut scored: Vec<(usize, CatalogItem)> = guard
            .iter()
            .filter_map(|item| {
                let hay = fold_vietnamese(&format!(
                    "{} {} {} {}",
                    item.sku, item.name, item.category, item.notes
                ));
                let score = tokens.iter().filter(|t| hay.contains(t.as_str())).count();
                if score > 0 {
                    Some((score, item.clone()))
                } else {
                    None
                }
            })
            .collect();
        scored.sort_by_key(|a| std::cmp::Reverse(a.0));
        scored
            .into_iter()
            .take(limit.max(1))
            .map(|(_, i)| i)
            .collect()
    }

    pub fn save_kb_docs(&self, docs: &[KnowledgeDoc]) {
        self.persist_json("kb_docs.json", docs);
    }

    pub fn load_persisted_kb_docs(&self) -> Option<Vec<KnowledgeDoc>> {
        self.data_dir
            .as_ref()
            .and_then(|d| load_json::<Vec<KnowledgeDoc>>(&d.join("kb_docs.json")))
    }

    pub fn register_custom_tool(&self, mut tool: CustomHttpTool) -> MeshResult<CustomHttpTool> {
        let clean_name = tool.name.trim().to_ascii_lowercase().replace(' ', "_");
        if clean_name.len() < 2
            || clean_name.len() > 48
            || !clean_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(MeshError::Validation(
                "Tool name must be 2-48 chars matching [a-z0-9_-]".into(),
            ));
        }
        tool.name = clean_name;
        tool.method = tool.method.trim().to_ascii_uppercase();
        if tool.method != "GET" && tool.method != "POST" {
            return Err(MeshError::Validation(
                "Custom HTTP tool method must be GET or POST".into(),
            ));
        }
        if tool.required_scope.trim().is_empty() {
            tool.required_scope = "read:*".into();
        }
        validate_public_http_url(&tool.url_template)?;

        let mut guard = self.custom_tools.write();
        if let Some(existing) = guard.iter_mut().find(|t| t.name == tool.name) {
            *existing = tool.clone();
        } else {
            guard.push(tool.clone());
        }
        self.persist_json("custom_tools.json", &*guard);
        Ok(tool)
    }

    pub fn delete_custom_tool(&self, name: &str) -> bool {
        let mut guard = self.custom_tools.write();
        let before = guard.len();
        guard.retain(|t| t.name != name);
        let removed = guard.len() < before;
        if removed {
            self.persist_json("custom_tools.json", &*guard);
        }
        removed
    }

    pub fn list_custom_tools(&self) -> Vec<CustomHttpTool> {
        self.custom_tools.read().clone()
    }

    pub fn get_custom_tool(&self, name: &str) -> Option<CustomHttpTool> {
        self.custom_tools
            .read()
            .iter()
            .find(|t| t.name == name)
            .cloned()
    }

    pub fn custom_mcp_definitions(&self) -> Vec<McpToolDef> {
        self.custom_tools
            .read()
            .iter()
            .map(|t| {
                let vars = extract_template_vars(&t.url_template);
                let mut props = serde_json::Map::new();
                for v in &vars {
                    props.insert(v.clone(), json!({ "type": "string" }));
                }
                if t.method == "POST" {
                    props.insert("body".into(), json!({ "type": "object" }));
                }
                McpToolDef {
                    name: t.name.clone(),
                    description: format!("[Custom REST {}] {}", t.method, t.description),
                    input_schema: json!({
                        "type": "object",
                        "properties": props,
                        "required": vars
                    }),
                    required_scope: t.required_scope.clone(),
                }
            })
            .collect()
    }

    pub async fn execute_custom_tool(
        &self,
        tool: &CustomHttpTool,
        args: &Value,
    ) -> MeshResult<Value> {
        let mut rendered = tool.url_template.clone();
        for var in extract_template_vars(&tool.url_template) {
            let val = args
                .get(&var)
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .unwrap_or_default();
            let encoded: String = form_urlencoded::byte_serialize(val.as_bytes()).collect();
            rendered = rendered.replace(&format!("{{{{{var}}}}}"), &encoded);
        }
        let parsed = validate_public_http_url(&rendered)?;
        let req = match tool.method.as_str() {
            "POST" => {
                let b = self.http.post(parsed.as_str());
                let body = args.get("body").unwrap_or(args);
                b.json(body)
            }
            _ => self.http.get(parsed.as_str()),
        };

        let resp = req
            .send()
            .await
            .map_err(|e| MeshError::Adapter(format!("Custom tool request failed: {e}")))?;
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        let body = serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text));
        Ok(json!({
            "tool": tool.name,
            "method": tool.method,
            "url": parsed.as_str(),
            "status": status,
            "body": body
        }))
    }

    pub fn get_llm_public(&self) -> LlmConfigPublic {
        let cfg = self.llm_config.read();
        let key = cfg.api_key.as_deref().unwrap_or("");
        let hint = if key.len() > 8 {
            format!("{}...{}", &key[..4], &key[key.len() - 4..])
        } else if key.is_empty() {
            "".into()
        } else {
            "****".into()
        };
        LlmConfigPublic {
            provider: cfg.provider.clone(),
            base_url: cfg.base_url.clone(),
            model: cfg.model.clone(),
            has_api_key: !key.is_empty(),
            api_key_hint: hint,
        }
    }

    pub fn set_llm_config(&self, incoming: LlmConfig) -> LlmConfigPublic {
        let mut guard = self.llm_config.write();
        guard.provider = incoming.provider;
        guard.base_url = incoming.base_url;
        guard.model = incoming.model;
        if let Some(k) = incoming.api_key {
            let trimmed = k.trim().to_string();
            if !trimmed.is_empty() {
                guard.api_key = Some(trimmed);
            }
        }
        self.persist_json("llm_config.json", &*guard);
        drop(guard);
        self.get_llm_public()
    }

    pub async fn call_byok_llm(
        &self,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Option<(String, String)> {
        let cfg = self.llm_config.read().clone();
        match cfg.provider.as_str() {
            "gemini" => {
                let key = cfg.api_key.as_deref()?;
                let model = if cfg.model.is_empty() {
                    "gemini-2.0-flash"
                } else {
                    &cfg.model
                };
                let url = format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={key}"
                );
                let payload = json!({
                    "systemInstruction": { "parts": [{ "text": system_prompt }] },
                    "contents": [{ "parts": [{ "text": user_prompt }] }]
                });
                let resp = self.http.post(url).json(&payload).send().await.ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let val: Value = resp.json().await.ok()?;
                let text = val["candidates"][0]["content"]["parts"][0]["text"]
                    .as_str()?
                    .to_string();
                Some((text, format!("byok:gemini:{model}")))
            }
            "openai" => {
                let key = cfg.api_key.as_deref()?;
                let base = if cfg.base_url.trim().is_empty() {
                    "https://api.openai.com/v1"
                } else {
                    cfg.base_url.trim().trim_end_matches('/')
                };
                let model = if cfg.model.is_empty() {
                    "gpt-4o-mini"
                } else {
                    &cfg.model
                };
                let url = format!("{base}/chat/completions");
                let payload = json!({
                    "model": model,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_prompt }
                    ]
                });
                let resp = self
                    .http
                    .post(url)
                    .bearer_auth(key)
                    .json(&payload)
                    .send()
                    .await
                    .ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let val: Value = resp.json().await.ok()?;
                let text = val["choices"][0]["message"]["content"]
                    .as_str()?
                    .to_string();
                Some((text, format!("byok:openai:{model}")))
            }
            "ollama" => {
                let base = if cfg.base_url.trim().is_empty() {
                    "http://127.0.0.1:11434"
                } else {
                    cfg.base_url.trim().trim_end_matches('/')
                };
                let model = if cfg.model.is_empty() {
                    "qwen2.5:7b"
                } else {
                    &cfg.model
                };
                let url = format!("{base}/api/chat");
                let payload = json!({
                    "model": model,
                    "stream": false,
                    "messages": [
                        { "role": "system", "content": system_prompt },
                        { "role": "user", "content": user_prompt }
                    ]
                });
                let resp = self.http.post(url).json(&payload).send().await.ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let val: Value = resp.json().await.ok()?;
                let text = val["message"]["content"].as_str()?.to_string();
                Some((text, format!("byok:ollama:{model}")))
            }
            _ => None,
        }
    }

    fn persist_json<T: Serialize + ?Sized>(&self, filename: &str, value: &T) {
        let Some(ref dir) = self.data_dir else {
            return;
        };
        if let Ok(json_str) = serde_json::to_string_pretty(value) {
            let _ = fs::write(dir.join(filename), json_str);
        }
    }
}

pub fn validate_public_http_url(raw_template: &str) -> MeshResult<Url> {
    let mut probe = raw_template.trim().to_string();
    for var in extract_template_vars(&probe) {
        probe = probe.replace(&format!("{{{{{var}}}}}"), "sample");
    }
    let parsed =
        Url::parse(&probe).map_err(|e| MeshError::Validation(format!("Invalid URL: {e}")))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(MeshError::Forbidden(
            "Only http:// or https:// URLs are allowed".into(),
        ));
    }
    let allow_local = std::env::var("AGENTMESH_ALLOW_LOCAL_HTTP").as_deref() == Ok("1");
    if allow_local {
        return Ok(parsed);
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| MeshError::Validation("URL is missing a host".into()))?
        .trim_matches(['[', ']'])
        .to_ascii_lowercase();
    if host == "localhost"
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
    {
        return Err(MeshError::Forbidden(format!(
            "SSRF guard blocked local/internal host '{host}'"
        )));
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        let blocked = match ip {
            IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
            }
            IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
            }
        };
        if blocked {
            return Err(MeshError::Forbidden(format!(
                "SSRF guard blocked private/loopback IP '{host}'"
            )));
        }
    }
    Ok(parsed)
}

fn extract_template_vars(template: &str) -> Vec<String> {
    let mut vars = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        if let Some(end) = after.find("}}") {
            let name = after[..end].trim().to_string();
            if !name.is_empty() && !vars.contains(&name) {
                vars.push(name);
            }
            rest = &after[end + 2..];
        } else {
            break;
        }
    }
    vars
}

fn load_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn default_fashion_catalog() -> Vec<CatalogItem> {
    vec![
        CatalogItem {
            sku: "POLO-01".into(),
            name: "Áo Polo Nam Cotton Pique Thoáng Mát".into(),
            price_vnd: 289000,
            stock: 42,
            category: "Áo Nam".into(),
            notes: "Đủ size M, L, XL, 2XL. Đen, Trắng, Xanh Navy.".into(),
        },
        CatalogItem {
            sku: "JEAN-02".into(),
            name: "Quần Jean Slimfit Co Giãn 4 Chiều".into(),
            price_vnd: 450000,
            stock: 19,
            category: "Quần Nam".into(),
            notes: "Size 29-34. Giặt không ra màu, bảo hành đường chỉ.".into(),
        },
        CatalogItem {
            sku: "VAY-03".into(),
            name: "Váy Midi Linen Cổ Vuông Mùa Hè".into(),
            price_vnd: 520000,
            stock: 14,
            category: "Thời trang Nữ".into(),
            notes: "Chất linen tưng mềm nhẹ, size S, M, L.".into(),
        },
    ]
}

pub fn fashion_docs(tenant_id: &str) -> Vec<KnowledgeDoc> {
    vec![
        KnowledgeDoc {
            doc_id: "SHOP-SHIP-01".into(),
            title: "Chính sách Giao hàng & Freeship Shop".into(),
            tenant_id: tenant_id.into(),
            allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
            source_uri: "kb://shop/shipping.md".into(),
            content: "Miễn phí vận chuyển (Freeship) toàn quốc cho đơn từ 499.000đ. Nội thành giao trong 24h, tỉnh 2-3 ngày. Phí ship tiêu chuẩn 25.000đ.".into(),
        },
        KnowledgeDoc {
            doc_id: "SHOP-RET-02".into(),
            title: "Chính sách Đổi trả & Hoàn tiền trong 7 ngày".into(),
            tenant_id: tenant_id.into(),
            allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
            source_uri: "kb://shop/returns.md".into(),
            content: "Hỗ trợ đổi size miễn phí trong 7 ngày nếu sản phẩm còn nguyên tem mác. Mọi yêu cầu hoàn tiền hoặc giảm giá riêng (>10%) cần Quản lý Shop xác nhận duyệt.".into(),
        },
    ]
}

fn coffee_catalog() -> Vec<CatalogItem> {
    vec![
        CatalogItem {
            sku: "CF-MUOI".into(),
            name: "Cà Phê Muối Kem Béo Đặc Biệt (Ly Lớn)".into(),
            price_vnd: 39000,
            stock: 120,
            category: "Đồ uống Signature".into(),
            notes: "Có tùy chọn ít đường, ít đá. Giao nóng/đá riêng.".into(),
        },
        CatalogItem {
            sku: "TS-OLONG".into(),
            name: "Trà Sữa Ô Long Nướng Trân Châu Trắng".into(),
            price_vnd: 45000,
            stock: 85,
            category: "Trà Sữa".into(),
            notes: "Topping thêm trân châu 8.000đ, pudding 10.000đ.".into(),
        },
    ]
}

fn coffee_docs(tenant_id: &str) -> Vec<KnowledgeDoc> {
    vec![KnowledgeDoc {
        doc_id: "CAFE-DELIV-01".into(),
        title: "Chính sách Giao Đồ Uống & Đơn Nhóm Văn Phòng".into(),
        tenant_id: tenant_id.into(),
        allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
        source_uri: "kb://cafe/delivery.md".into(),
        content: "Freeship bán kính 3km cho đơn từ 150.000đ. Đơn văn phòng từ 10 ly tặng 1 ly cùng loại (cần Chủ quán bấm duyệt xuất hóa đơn).".into(),
    }]
}

fn b2b_catalog() -> Vec<CatalogItem> {
    vec![
        CatalogItem {
            sku: "ENT-SEAT-100".into(),
            name: "Gói Bản quyền Doanh nghiệp 100 Nhân sự".into(),
            price_vnd: 115000000,
            stock: 99,
            category: "Enterprise License".into(),
            notes: "Hỗ trợ SLA 99.95%, tích hợp CRM/ERP nội bộ & Voice AI.".into(),
        },
        CatalogItem {
            sku: "SME-STARTER".into(),
            name: "Gói Khởi động Dữ liệu & Chatbot SME".into(),
            price_vnd: 12500000,
            stock: 99,
            category: "SME Package".into(),
            notes: "Bao gồm 26 công cụ MCP & bảo mật ẩn PII.".into(),
        },
    ]
}

fn b2b_docs(tenant_id: &str) -> Vec<KnowledgeDoc> {
    vec![KnowledgeDoc {
        doc_id: "B2B-SLA-01".into(),
        title: "Chính sách SLA B2B & Chiết khấu Gia hạn".into(),
        tenant_id: tenant_id.into(),
        allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
        source_uri: "kb://b2b/sla.md".into(),
        content: "Khách hàng Enterprise được hỗ trợ 10% credit nếu sự cố chậm trễ SLA > 12h. Mọi quyết định chiết khấu cần Giám đốc Kinh doanh phê duyệt qua hàng đợi HITL.".into(),
    }]
}
