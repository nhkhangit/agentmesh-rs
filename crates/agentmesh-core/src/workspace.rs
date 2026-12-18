//! Real Business Workspace Store: Persistent CSV Catalog, Vietnamese Presets,
//! Dynamic REST-to-MCP Tool Studio (SSRF-guarded), and BYOK LLM Gateway.

use std::collections::HashSet;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::Utc;
use hmac::{Hmac, Mac};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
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
pub struct ShopProfile {
    pub shop_name: String,
    pub tagline: String,
    pub hotline: String,
    pub greeting: String,
    pub accent_color: String,
}

impl Default for ShopProfile {
    fn default() -> Self {
        Self {
            shop_name: "Shop Thời Trang Nắng".into(),
            tagline: "Tư vấn giá, size & tồn kho tức thì".into(),
            hotline: "0909 888 123".into(),
            greeting: "Xin chào! Mình là Trợ lý AI của Shop Thời Trang Nắng. Bạn cần hỏi giá sản phẩm, chọn size, hay chính sách đổi trả & freeship ạ?".into(),
            accent_color: "#0284c7".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerOrder {
    pub order_id: String,
    pub created_at: String,
    pub customer_name: String,
    pub phone: String,
    pub sku: String,
    pub product_name: String,
    pub price_vnd: u64,
    pub quantity: u32,
    pub note: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatLogEntry {
    pub log_id: String,
    pub created_at: String,
    pub message_redacted: String,
    pub reply_preview: String,
    pub matched_skus: Vec<String>,
    pub pii_redacted: usize,
    pub hitl_created: Option<String>,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZaloConfig {
    pub oa_id: String,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub secret_key: Option<String>,
    #[serde(default = "default_true")]
    pub auto_reply: bool,
}

fn default_true() -> bool {
    true
}

impl Default for ZaloConfig {
    fn default() -> Self {
        Self {
            oa_id: String::new(),
            access_token: None,
            secret_key: None,
            auto_reply: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZaloConfigPublic {
    pub oa_id: String,
    pub has_access_token: bool,
    pub token_hint: String,
    pub has_secret_key: bool,
    pub auto_reply: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramConfig {
    #[serde(default)]
    pub bot_token: Option<String>,
    #[serde(default)]
    pub bot_username: String,
    #[serde(default = "default_tg_secret")]
    pub secret_token: String,
    #[serde(default = "default_true")]
    pub auto_reply: bool,
}

fn default_tg_secret() -> String {
    "agentmesh-tg-secret".into()
}

impl Default for TelegramConfig {
    fn default() -> Self {
        Self {
            bot_token: None,
            bot_username: String::new(),
            secret_token: default_tg_secret(),
            auto_reply: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramConfigPublic {
    pub bot_username: String,
    pub has_bot_token: bool,
    pub token_hint: String,
    pub secret_token: String,
    pub auto_reply: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FacebookConfig {
    #[serde(default)]
    pub page_id: String,
    #[serde(default)]
    pub page_access_token: Option<String>,
    #[serde(default)]
    pub app_secret: Option<String>,
    #[serde(default = "default_fb_verify")]
    pub verify_token: String,
    #[serde(default = "default_true")]
    pub auto_reply: bool,
}

fn default_fb_verify() -> String {
    "agentmesh-fb-verify".into()
}

impl Default for FacebookConfig {
    fn default() -> Self {
        Self {
            page_id: String::new(),
            page_access_token: None,
            app_secret: None,
            verify_token: default_fb_verify(),
            auto_reply: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FacebookConfigPublic {
    pub page_id: String,
    pub has_page_token: bool,
    pub token_hint: String,
    pub has_app_secret: bool,
    pub verify_token: String,
    pub auto_reply: bool,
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
    profile: RwLock<ShopProfile>,
    orders: RwLock<Vec<CustomerOrder>>,
    chat_logs: RwLock<Vec<ChatLogEntry>>,
    zalo_config: RwLock<ZaloConfig>,
    telegram_config: RwLock<TelegramConfig>,
    facebook_config: RwLock<FacebookConfig>,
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

        let profile = dir
            .as_ref()
            .and_then(|d| load_json::<ShopProfile>(&d.join("shop_profile.json")))
            .unwrap_or_default();

        let orders = dir
            .as_ref()
            .and_then(|d| load_json::<Vec<CustomerOrder>>(&d.join("orders.json")))
            .unwrap_or_default();

        let chat_logs = dir
            .as_ref()
            .and_then(|d| load_json::<Vec<ChatLogEntry>>(&d.join("chat_logs.json")))
            .unwrap_or_default();

        let zalo_config = dir
            .as_ref()
            .and_then(|d| load_json::<ZaloConfig>(&d.join("zalo_config.json")))
            .unwrap_or_default();

        let telegram_config = dir
            .as_ref()
            .and_then(|d| load_json::<TelegramConfig>(&d.join("telegram_config.json")))
            .unwrap_or_default();

        let facebook_config = dir
            .as_ref()
            .and_then(|d| load_json::<FacebookConfig>(&d.join("facebook_config.json")))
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
            profile: RwLock::new(profile),
            orders: RwLock::new(orders),
            chat_logs: RwLock::new(chat_logs),
            zalo_config: RwLock::new(zalo_config),
            telegram_config: RwLock::new(telegram_config),
            facebook_config: RwLock::new(facebook_config),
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

    pub fn add_single_item(&self, mut item: CatalogItem) -> CatalogItem {
        let mut guard = self.catalog.write();
        if item.sku.trim().is_empty() {
            item.sku = format!("SP-{:02}", guard.len() + 1);
        } else {
            item.sku = item.sku.trim().to_string();
        }
        item.name = item.name.trim().to_string();
        if item.category.trim().is_empty() {
            item.category = "Sản phẩm".into();
        } else {
            item.category = item.category.trim().to_string();
        }
        item.notes = item.notes.trim().to_string();
        if let Some(existing) = guard
            .iter_mut()
            .find(|c| c.sku.eq_ignore_ascii_case(&item.sku))
        {
            *existing = item.clone();
        } else {
            guard.push(item.clone());
        }
        self.persist_json("catalog.json", &*guard);
        item
    }

    pub fn get_profile(&self) -> ShopProfile {
        self.profile.read().clone()
    }

    pub fn set_profile(&self, mut next: ShopProfile) -> ShopProfile {
        if next.shop_name.trim().is_empty() {
            next.shop_name = "Cửa hàng của bạn".into();
        } else {
            next.shop_name = next.shop_name.trim().to_string();
        }
        next.tagline = next.tagline.trim().to_string();
        next.hotline = next.hotline.trim().to_string();
        if next.greeting.trim().is_empty() {
            next.greeting = format!(
                "Xin chào! Mình là Trợ lý AI của {}. Mình có thể hỗ trợ báo giá, kiểm tra tồn kho và đặt hàng nhanh cho bạn ạ!",
                next.shop_name
            );
        }
        if !next.accent_color.starts_with('#') || next.accent_color.len() > 16 {
            next.accent_color = "#0284c7".into();
        }
        *self.profile.write() = next.clone();
        self.persist_json("shop_profile.json", &next);
        next
    }

    pub fn delete_catalog_item(&self, sku: &str) -> bool {
        let mut guard = self.catalog.write();
        let before = guard.len();
        guard.retain(|c| !c.sku.eq_ignore_ascii_case(sku));
        if guard.len() < before {
            self.persist_json("catalog.json", &*guard);
            true
        } else {
            false
        }
    }

    pub fn create_order(
        &self,
        customer_name: &str,
        phone: &str,
        sku: &str,
        quantity: u32,
        note: &str,
    ) -> CustomerOrder {
        let prod = self
            .catalog
            .read()
            .iter()
            .find(|c| c.sku.eq_ignore_ascii_case(sku))
            .cloned();
        let mut orders = self.orders.write();
        let order = CustomerOrder {
            order_id: format!("DH-{:04}", orders.len() + 101),
            created_at: Utc::now().to_rfc3339(),
            customer_name: customer_name.trim().to_string(),
            phone: phone.trim().to_string(),
            sku: prod
                .as_ref()
                .map(|p| p.sku.clone())
                .unwrap_or_else(|| sku.to_string()),
            product_name: prod
                .as_ref()
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Tư vấn đặt hàng".into()),
            price_vnd: prod.as_ref().map(|p| p.price_vnd).unwrap_or(0) * quantity.max(1) as u64,
            quantity: quantity.max(1),
            note: note.trim().to_string(),
            status: "moi".into(),
        };
        orders.insert(0, order.clone());
        if orders.len() > 200 {
            orders.truncate(200);
        }
        self.persist_json("orders.json", &*orders);
        order
    }

    pub fn list_orders(&self) -> Vec<CustomerOrder> {
        self.orders.read().clone()
    }

    pub fn update_order_status(&self, order_id: &str, status: &str) -> Option<CustomerOrder> {
        let mut orders = self.orders.write();
        let found = orders.iter_mut().find(|o| o.order_id == order_id)?;
        found.status = match status {
            "confirmed" | "da_goi" => "da_goi".into(),
            "done" | "hoan_tat" => "hoan_tat".into(),
            "cancelled" | "huy" => "huy".into(),
            _ => "moi".into(),
        };
        let cloned = found.clone();
        self.persist_json("orders.json", &*orders);
        Some(cloned)
    }

    pub fn record_chat_log(&self, mut entry: ChatLogEntry) {
        if entry.created_at.trim().is_empty() {
            entry.created_at = Utc::now().to_rfc3339();
        }
        let mut logs = self.chat_logs.write();
        logs.insert(0, entry);
        if logs.len() > 100 {
            logs.truncate(100);
        }
        self.persist_json("chat_logs.json", &*logs);
    }

    pub fn list_chat_logs(&self, limit: usize) -> Vec<ChatLogEntry> {
        self.chat_logs
            .read()
            .iter()
            .take(limit.max(1))
            .cloned()
            .collect()
    }

    pub fn load_preset(
        &self,
        preset: &str,
        tenant_id: &str,
    ) -> (Vec<CatalogItem>, Vec<KnowledgeDoc>) {
        let (items, docs, next_profile) = match preset {
            "coffee_shop" => (
                coffee_catalog(),
                coffee_docs(tenant_id),
                ShopProfile {
                    shop_name: "Tiệm Cà Phê & Trà Mây".into(),
                    tagline: "Menu đồ uống tươi & giao tận văn phòng".into(),
                    hotline: "0908 555 234".into(),
                    greeting: "Chào bạn! Tiệm Cà Phê & Trà Mây gửi bạn menu Cà Phê Muối & Trà Sữa Ô Long hôm nay. Bạn muốn đặt mấy ly ạ?".into(),
                    accent_color: "#0284c7".into(),
                },
            ),
            "spa_clinic" => (
                spa_catalog(),
                spa_docs(tenant_id),
                ShopProfile {
                    shop_name: "An Nhiên Spa & Clinic".into(),
                    tagline: "Chăm sóc da & thư giãn chuẩn chuyên gia".into(),
                    hotline: "0912 333 789".into(),
                    greeting: "Xin chào! An Nhiên Spa sẵn sàng tư vấn liệu trình và đặt lịch hẹn giữ chỗ giúp bạn ạ.".into(),
                    accent_color: "#0284c7".into(),
                },
            ),
            "b2b_enterprise" => (
                b2b_catalog(),
                b2b_docs(tenant_id),
                ShopProfile {
                    shop_name: "Geometal B2B Solutions".into(),
                    tagline: "Tư vấn gói Doanh nghiệp & SLA hỗ trợ".into(),
                    hotline: "1900 6868".into(),
                    greeting: "Xin chào! Đội ngũ tư vấn Doanh nghiệp sẵn sàng báo giá gói SME/Enterprise và chính sách SLA.".into(),
                    accent_color: "#0284c7".into(),
                },
            ),
            _ => (default_fashion_catalog(), fashion_docs(tenant_id), ShopProfile::default()),
        };
        *self.catalog.write() = items.clone();
        *self.profile.write() = next_profile.clone();
        self.persist_json("catalog.json", &items);
        self.persist_json("kb_docs.json", &docs);
        self.persist_json("shop_profile.json", &next_profile);
        (items, docs)
    }

    pub fn search_catalog(&self, query: &str, limit: usize) -> Vec<CatalogItem> {
        const STOP: &[&str] = &[
            "gia", "bao", "nhieu", "con", "khong", "hang", "cho", "minh", "shop", "ban", "voi",
            "nhu", "the", "nao", "cua", "duoc", "vay", "nhe", "can", "mua", "xin", "tu", "van",
            "giup", "mau", "size", "don", "san", "pham", "nay", "kia", "va", "thi", "co", "ai",
            "em", "anh", "chi", "loai", "nao", "may", "ngay", "how", "much", "price", "the", "and",
            "for", "with", "are", "you", "can", "get",
        ];
        let q_fold = fold_vietnamese(query);
        let tokens: HashSet<String> = q_fold
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| s.len() >= 2 && !STOP.contains(s))
            .map(ToString::to_string)
            .collect();
        let guard = self.catalog.read();
        let wants_all = q_fold.contains("menu")
            || q_fold.contains("bang gia")
            || q_fold.contains("co gi")
            || q_fold.contains("tat ca")
            || q_fold.contains("san pham nao");
        if tokens.is_empty() || wants_all {
            return if wants_all || q_fold.trim().is_empty() {
                guard.iter().take(limit).cloned().collect()
            } else {
                Vec::new()
            };
        }
        let mut scored: Vec<(usize, CatalogItem)> = guard
            .iter()
            .filter_map(|item| {
                let sku_fold = fold_vietnamese(&item.sku);
                let name_terms: HashSet<String> = fold_vietnamese(&item.name)
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|s| s.len() >= 2)
                    .map(ToString::to_string)
                    .collect();
                let cat_terms: HashSet<String> = fold_vietnamese(&item.category)
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|s| s.len() >= 2)
                    .map(ToString::to_string)
                    .collect();
                let note_terms: HashSet<String> = fold_vietnamese(&item.notes)
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|s| s.len() >= 2)
                    .map(ToString::to_string)
                    .collect();
                let mut score = 0usize;
                for t in &tokens {
                    if sku_fold == *t || sku_fold.contains(t.as_str()) {
                        score += 10;
                    }
                    if name_terms.contains(t.as_str()) {
                        score += 4;
                    }
                    if cat_terms.contains(t.as_str()) {
                        score += 2;
                    }
                    if note_terms.contains(t.as_str()) {
                        score += 1;
                    }
                }
                if score >= 2 {
                    Some((score, item.clone()))
                } else {
                    None
                }
            })
            .collect();
        scored.sort_by_key(|a| std::cmp::Reverse(a.0));
        let top = scored.first().map(|(s, _)| *s).unwrap_or(0);
        scored
            .into_iter()
            .filter(|(s, _)| s * 2 >= top)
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

    pub fn get_zalo_public(&self) -> ZaloConfigPublic {
        let cfg = self.zalo_config.read();
        let tok = cfg.access_token.as_deref().unwrap_or("");
        let hint = if tok.len() >= 8 {
            format!("{}...{}", &tok[..4], &tok[tok.len() - 4..])
        } else if tok.is_empty() {
            "".into()
        } else {
            "****".into()
        };
        ZaloConfigPublic {
            oa_id: cfg.oa_id.clone(),
            has_access_token: !tok.is_empty(),
            token_hint: hint,
            has_secret_key: cfg
                .secret_key
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false),
            auto_reply: cfg.auto_reply,
        }
    }

    pub fn set_zalo_config(&self, incoming: ZaloConfig) -> ZaloConfigPublic {
        let mut guard = self.zalo_config.write();
        guard.oa_id = incoming.oa_id.trim().to_string();
        guard.auto_reply = incoming.auto_reply;
        if let Some(t) = incoming.access_token {
            let trimmed = t.trim().to_string();
            if !trimmed.is_empty() {
                guard.access_token = Some(trimmed);
            }
        }
        if let Some(s) = incoming.secret_key {
            let trimmed = s.trim().to_string();
            if !trimmed.is_empty() {
                guard.secret_key = Some(trimmed);
            }
        }
        self.persist_json("zalo_config.json", &*guard);
        drop(guard);
        self.get_zalo_public()
    }

    /// Verify Zalo OA Webhook v3 signature (`X-ZEvent-Signature: mac=sha256(app_id + data + timestamp + secret_key)`).
    pub fn verify_zalo_signature(
        &self,
        app_id: &str,
        raw_body: &str,
        timestamp: &str,
        sig_header: Option<&str>,
    ) -> bool {
        let cfg = self.zalo_config.read();
        let Some(ref secret) = cfg.secret_key else {
            return true;
        };
        if secret.trim().is_empty() {
            return true;
        }
        let Some(hdr) = sig_header else {
            return false;
        };
        let provided = hdr.trim().strip_prefix("mac=").unwrap_or(hdr.trim());
        let mut hasher = Sha256::new();
        hasher.update(app_id.as_bytes());
        hasher.update(raw_body.as_bytes());
        hasher.update(timestamp.as_bytes());
        hasher.update(secret.trim().as_bytes());
        let expected = hex::encode(hasher.finalize());
        expected.eq_ignore_ascii_case(provided)
    }

    pub async fn send_zalo_oa_reply(&self, user_id: &str, text: &str) -> Result<Value, String> {
        let cfg = self.zalo_config.read().clone();
        let Some(token) = cfg.access_token.filter(|t| !t.trim().is_empty()) else {
            return Ok(json!({ "delivered": false, "mode": "dry_run_no_token" }));
        };
        if !cfg.auto_reply || user_id.trim().is_empty() {
            return Ok(json!({ "delivered": false, "mode": "auto_reply_disabled" }));
        }
        let resp = self
            .http
            .post("https://openapi.zalo.me/v3.0/oa/message/cs")
            .header("access_token", token)
            .json(&json!({
                "recipient": { "user_id": user_id },
                "message": { "text": text }
            }))
            .send()
            .await
            .map_err(|e| format!("Zalo OpenAPI request failed: {e}"))?;
        let status = resp.status().as_u16();
        let body: Value = resp
            .json()
            .await
            .unwrap_or_else(|_| json!({ "raw": "non-json" }));
        Ok(json!({
            "delivered": (200..300).contains(&status),
            "http_status": status,
            "zalo_response": body
        }))
    }

    pub fn get_telegram_public(&self) -> TelegramConfigPublic {
        let cfg = self.telegram_config.read();
        let tok = cfg.bot_token.as_deref().unwrap_or("");
        let hint = mask_secret_hint(tok);
        TelegramConfigPublic {
            bot_username: cfg.bot_username.clone(),
            has_bot_token: !tok.is_empty(),
            token_hint: hint,
            secret_token: cfg.secret_token.clone(),
            auto_reply: cfg.auto_reply,
        }
    }

    pub fn set_telegram_config(&self, incoming: TelegramConfig) -> TelegramConfigPublic {
        let mut guard = self.telegram_config.write();
        guard.bot_username = incoming
            .bot_username
            .trim()
            .trim_start_matches('@')
            .to_string();
        if !incoming.secret_token.trim().is_empty() {
            guard.secret_token = incoming.secret_token.trim().to_string();
        }
        guard.auto_reply = incoming.auto_reply;
        if let Some(t) = incoming.bot_token {
            let trimmed = t.trim().to_string();
            if !trimmed.is_empty() {
                guard.bot_token = Some(trimmed);
            }
        }
        self.persist_json("telegram_config.json", &*guard);
        drop(guard);
        self.get_telegram_public()
    }

    pub fn verify_telegram_secret(&self, header: Option<&str>) -> bool {
        let cfg = self.telegram_config.read();
        let has_token = cfg
            .bot_token
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !has_token {
            return true;
        }
        match header {
            Some(h) => h.trim() == cfg.secret_token.trim(),
            None => false,
        }
    }

    pub async fn register_telegram_webhook(&self, webhook_url: &str) -> Result<Value, String> {
        let cfg = self.telegram_config.read().clone();
        let Some(token) = cfg.bot_token.filter(|t| !t.trim().is_empty()) else {
            return Ok(json!({ "registered": false, "mode": "dry_run_no_token" }));
        };
        let url = format!("https://api.telegram.org/bot{token}/setWebhook");
        let resp = self
            .http
            .post(url)
            .json(&json!({
                "url": webhook_url,
                "secret_token": cfg.secret_token,
            }))
            .send()
            .await
            .map_err(|e| format!("Telegram setWebhook failed: {e}"))?;
        let status = resp.status().as_u16();
        let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        Ok(json!({
            "registered": body["ok"].as_bool().unwrap_or((200..300).contains(&status)),
            "http_status": status,
            "telegram_response": body
        }))
    }

    pub async fn send_telegram_reply(&self, chat_id: i64, text: &str) -> Result<Value, String> {
        let cfg = self.telegram_config.read().clone();
        let Some(token) = cfg.bot_token.filter(|t| !t.trim().is_empty()) else {
            return Ok(json!({ "delivered": false, "mode": "dry_run_no_token" }));
        };
        if !cfg.auto_reply || chat_id == 0 {
            return Ok(json!({ "delivered": false, "mode": "auto_reply_disabled" }));
        }
        let url = format!("https://api.telegram.org/bot{token}/sendMessage");
        let resp = self
            .http
            .post(url)
            .json(&json!({
                "chat_id": chat_id,
                "text": text,
            }))
            .send()
            .await
            .map_err(|e| format!("Telegram sendMessage failed: {e}"))?;
        let status = resp.status().as_u16();
        let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        Ok(json!({
            "delivered": body["ok"].as_bool().unwrap_or((200..300).contains(&status)),
            "http_status": status,
            "telegram_response": body
        }))
    }

    pub fn get_facebook_public(&self) -> FacebookConfigPublic {
        let cfg = self.facebook_config.read();
        let tok = cfg.page_access_token.as_deref().unwrap_or("");
        FacebookConfigPublic {
            page_id: cfg.page_id.clone(),
            has_page_token: !tok.is_empty(),
            token_hint: mask_secret_hint(tok),
            has_app_secret: cfg
                .app_secret
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false),
            verify_token: cfg.verify_token.clone(),
            auto_reply: cfg.auto_reply,
        }
    }

    pub fn set_facebook_config(&self, incoming: FacebookConfig) -> FacebookConfigPublic {
        let mut guard = self.facebook_config.write();
        guard.page_id = incoming.page_id.trim().to_string();
        if !incoming.verify_token.trim().is_empty() {
            guard.verify_token = incoming.verify_token.trim().to_string();
        }
        guard.auto_reply = incoming.auto_reply;
        if let Some(t) = incoming.page_access_token {
            let trimmed = t.trim().to_string();
            if !trimmed.is_empty() {
                guard.page_access_token = Some(trimmed);
            }
        }
        if let Some(s) = incoming.app_secret {
            let trimmed = s.trim().to_string();
            if !trimmed.is_empty() {
                guard.app_secret = Some(trimmed);
            }
        }
        self.persist_json("facebook_config.json", &*guard);
        drop(guard);
        self.get_facebook_public()
    }

    pub fn verify_facebook_hub_token(&self, provided: &str) -> bool {
        let cfg = self.facebook_config.read();
        !provided.trim().is_empty() && provided.trim() == cfg.verify_token.trim()
    }

    /// Verify Meta Messenger `X-Hub-Signature-256: sha256=<hex>` when app_secret is configured.
    pub fn verify_facebook_signature(&self, raw_body: &str, sig_header: Option<&str>) -> bool {
        let cfg = self.facebook_config.read();
        let Some(ref secret) = cfg.app_secret else {
            return true;
        };
        if secret.trim().is_empty() {
            return true;
        }
        let Some(hdr) = sig_header else {
            return false;
        };
        let provided = hdr.trim().strip_prefix("sha256=").unwrap_or(hdr.trim());
        let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.trim().as_bytes()) else {
            return false;
        };
        mac.update(raw_body.as_bytes());
        let expected = hex::encode(mac.finalize().into_bytes());
        expected.eq_ignore_ascii_case(provided)
    }

    pub async fn send_facebook_reply(&self, psid: &str, text: &str) -> Result<Value, String> {
        let cfg = self.facebook_config.read().clone();
        let Some(token) = cfg.page_access_token.filter(|t| !t.trim().is_empty()) else {
            return Ok(json!({ "delivered": false, "mode": "dry_run_no_token" }));
        };
        if !cfg.auto_reply || psid.trim().is_empty() {
            return Ok(json!({ "delivered": false, "mode": "auto_reply_disabled" }));
        }
        let url = format!("https://graph.facebook.com/v21.0/me/messages?access_token={token}");
        let resp = self
            .http
            .post(url)
            .json(&json!({
                "messaging_type": "RESPONSE",
                "recipient": { "id": psid },
                "message": { "text": text }
            }))
            .send()
            .await
            .map_err(|e| format!("Meta Send API failed: {e}"))?;
        let status = resp.status().as_u16();
        let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        Ok(json!({
            "delivered": (200..300).contains(&status),
            "http_status": status,
            "facebook_response": body
        }))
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

pub fn format_vnd(amount: u64) -> String {
    let s = amount.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 2);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    format!("{formatted}đ")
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

fn spa_catalog() -> Vec<CatalogItem> {
    vec![
        CatalogItem {
            sku: "SPA-SKIN-01".into(),
            name: "Liệu trình Chăm sóc Da Chuyên sâu 60 phút".into(),
            price_vnd: 350000,
            stock: 30,
            category: "Chăm sóc Da".into(),
            notes:
                "Làm sạch sâu, điện di tinh chất và đắp mặt nạ phục hồi. Đặt lịch trước 4 tiếng."
                    .into(),
        },
        CatalogItem {
            sku: "SPA-MASS-02".into(),
            name: "Massage Cổ Vai Gáy Thảo Dược 45 phút".into(),
            price_vnd: 250000,
            stock: 25,
            category: "Thư giãn".into(),
            notes: "Giảm đau mỏi văn phòng bằng tinh dầu gừng quế ấm.".into(),
        },
    ]
}

fn spa_docs(tenant_id: &str) -> Vec<KnowledgeDoc> {
    vec![
        KnowledgeDoc {
            doc_id: "SPA-BOOK-01".into(),
            title: "Quy định Đặt lịch & Dời lịch Spa".into(),
            tenant_id: tenant_id.into(),
            allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
            source_uri: "kb://spa/booking.md".into(),
            content: "Mở cửa 09:00 - 21:00 mỗi ngày. Khách được dời lịch miễn phí trước giờ hẹn ít nhất 4 tiếng.".into(),
        },
        KnowledgeDoc {
            doc_id: "SPA-VIP-02".into(),
            title: "Chính sách Gói Liệu trình & Giảm giá VIP".into(),
            tenant_id: tenant_id.into(),
            allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
            source_uri: "kb://spa/vip.md".into(),
            content: "Mua combo 5 buổi tặng 1 buổi. Mọi yêu cầu hoàn tiền hoặc giảm giá thêm (>10%) cần Chủ Spa xác nhận duyệt qua HITL.".into(),
        },
    ]
}

/// Interactive onboarding Guide Chatbot answering non-technical & engineer questions in Vietnamese.
pub fn answer_guide_question(question: &str, base_url: &str) -> Value {
    let base = base_url.trim_end_matches('/');
    let q = fold_vietnamese(question);

    if q.contains("wordpress")
        || q.contains("woocommerce")
        || q.contains("wp")
        || q.contains("plugin")
    {
        return json!({
            "reply": "Nếu bạn dùng WordPress hoặc WooCommerce, KHÔNG cần sửa code hay mở theme!\n\n1. Bấm tải file Plugin WordPress (.zip) có sẵn nút tải bên dưới.\n2. Trong trang Quản trị WordPress: vào Plugin → Cài mới → Tải plugin lên (Upload Plugin) → chọn file vừa tải → Cài đặt & Kích hoạt.\n3. Bong bóng chat của Shop sẽ tự động hiện góc dưới bên phải toàn bộ website của bạn (chỉnh nhãn nút dễ dàng trong Cài đặt → AgentMesh Chat).",
            "actions": [
                {
                    "label": "Tải Plugin WordPress (.zip) ↓",
                    "href": format!("{base}/downloads/agentmesh-wordpress-plugin.zip"),
                    "view": null,
                    "trigger": null
                },
                {
                    "label": "Mở Tab 2: WordPress Plugin",
                    "href": format!("{base}/app?view=workspace"),
                    "view": "workspace",
                    "trigger": "embed-wp"
                }
            ],
            "quick_replies": [
                "Không có website dùng Zalo sao?",
                "Cách thêm sản phẩm không cần gõ?",
                "Xem thử Bong bóng Chat ngay"
            ]
        });
    }

    if q.contains("telegram") || q.contains("botfather") {
        return json!({
            "reply": format!(
                "Gắn Bot lên Telegram cực nhanh trong 30 giây:\n\n1. Mở @BotFather trên Telegram, gõ /newbot để lấy mã Bot Token.\n2. Mở Tab 3 (Telegram Bot) bên dưới và dán Token vào → bấm \"Lưu & Tự gắn Webhook Telegram\".\n3. Khách nhắn trên Telegram là Bot tự động tra giá, tồn kho, che SĐT và gửi về Hộp thư của bạn ngay!\nWebhook: {base}/api/v1/webhooks/telegram"
            ),
            "actions": [
                {
                    "label": "Mở Tab 3: Kết nối Telegram ngay",
                    "href": format!("{base}/app?view=workspace"),
                    "view": "workspace",
                    "trigger": "embed-telegram"
                }
            ],
            "quick_replies": [
                "Gắn lên Facebook Messenger sao?",
                "Không có website dùng Zalo sao?",
                "Nhúng lên WordPress thì sao?"
            ]
        });
    }

    if q.contains("messenger")
        || q.contains("facebook")
        || q.contains("fanpage")
        || q.contains("meta")
    {
        return json!({
            "reply": format!(
                "Kết nối thẳng vào Facebook Messenger (Fanpage) qua 3 bước:\n\n1. Mở Tab 2 (Facebook Messenger), copy Webhook URL ({base}/api/v1/webhooks/facebook) và Verify Token (agentmesh-fb-verify).\n2. Dán vào Meta Developers → Messenger → Webhooks (bấm Verify and Save).\n3. Điền Page Access Token vào mục Cài đặt Fanpage → Khách nhắn Fanpage là Bot trả lời tự động ngay trong Messenger!"
            ),
            "actions": [
                {
                    "label": "Mở Tab 2: Facebook Messenger",
                    "href": format!("{base}/app?view=workspace"),
                    "view": "workspace",
                    "trigger": "embed-messenger"
                }
            ],
            "quick_replies": [
                "Gắn lên Telegram thì sao?",
                "Không có website dùng Zalo sao?",
                "Nhúng lên WordPress thì sao?"
            ]
        });
    }

    if q.contains("zalo")
        || q.contains("tiktok")
        || q.contains("khong co web")
        || q.contains("qr")
        || q.contains("quay")
        || q.contains("bio")
    {
        return json!({
            "reply": format!(
                "Không có website vẫn bán hàng tự động được ngay trên Zalo (2 cách):\n\n• Cách 1 (Zalo Cá nhân · 10 giây, không cần duyệt OA): Copy link {base}/chat hoặc tải ảnh Mã QR đặt trong Mẫu Tin Nhắn Nhanh Zalo / gửi cho khách. Khách bấm vào hỏi giá & bấm \"Đặt mua ngay\" là đơn tự chạy về mục Đơn khách đặt của bạn.\n• Cách 2 (Zalo OA tự trả lời ngay trong Zalo): Gắn Webhook URL {base}/api/v1/webhooks/zalo vào Zalo Developers + điền OA Access Token — khách nhắn trên Zalo OA là Bot đáp lại tức thì!"
            ),
            "actions": [
                {
                    "label": "Mở Tab 1: Zalo Cá nhân & Zalo OA",
                    "href": format!("{base}/app?view=workspace"),
                    "view": "workspace",
                    "trigger": "embed-social"
                },
                {
                    "label": "Mở thử Trang Chat Khách (/chat)",
                    "href": format!("{base}/chat"),
                    "view": null,
                    "trigger": null
                }
            ],
            "quick_replies": [
                "Nhúng lên WordPress thì sao?",
                "Cách thêm sản phẩm không cần gõ?",
                "Bảo mật SĐT và duyệt giảm giá sao?"
            ]
        });
    }

    if q.contains("nhung")
        || q.contains("website")
        || q.contains("haravan")
        || q.contains("sapo")
        || q.contains("shopify")
        || q.contains("ladipage")
        || q.contains("bong bong")
        || q.contains("widget")
        || q.contains("script")
    {
        return json!({
            "reply": format!(
                "Để gắn Bong bóng Chat góc phải lên website bán hàng (WordPress, Haravan, Sapo, Shopify hoặc Ladipage), bạn KHÔNG cần biết code — chỉ cần bấm Tab 1 (Website bán hàng), copy đúng 1 dòng dưới đây và dán vào phần Chân trang (Footer / trước </body>):\n\n<script src=\"{base}/widget.js\" data-label=\"Chat với Shop\" defer></script>\n\n• WordPress: Giao diện → Sửa chân trang hoặc plugin WPCode → Footer.\n• Haravan / Sapo / Shopify: Giao diện → Sửa theme.liquid → dán trước thẻ </body>.\n• Ladipage: Xuất bản → Mã chuyển đổi → Mã trước </body>."
            ),
            "actions": [
                {
                    "label": "Mở Bước 2: Lấy mã nhúng Website",
                    "href": format!("{base}/app?view=workspace"),
                    "view": "workspace",
                    "trigger": "embed-web"
                },
                {
                    "label": "Xem thử Bong bóng Chat ngay",
                    "href": "#",
                    "view": null,
                    "trigger": "preview-widget"
                }
            ],
            "quick_replies": [
                "Không có website dùng Zalo / QR sao?",
                "Cách thêm sản phẩm không cần gõ?",
                "Bảo mật SĐT và duyệt giảm giá sao?"
            ]
        });
    }

    if q.contains("csv")
        || q.contains("bang gia")
        || q.contains("them san pham")
        || q.contains("excel")
        || q.contains("gia")
    {
        return json!({
            "reply": "Bạn có 3 cách đưa bảng giá vào bot mà hầu như không phải gõ tay:\n1. Nhanh nhất (1 Click): Bấm chọn 1 trong 4 Bộ dữ liệu mẫu (Shop Thời Trang, Quán Cà Phê, Spa/Thẩm mỹ, B2B) ở Bước 1.\n2. Thêm 1 món nhanh: Mở mục \"+ Thêm sản phẩm\", chỉ cần gõ Tên món + Giá bán, hệ thống tự tạo mã SKU.\n3. Có sẵn Excel: Tải file Excel/CSV mẫu về sửa giá rồi chọn file — vừa chọn là tự động nạp ngay, không cần bấm thêm."
        ,
            "actions": [
                {
                    "label": "Tới Bước 1: Chọn ngành & Bảng giá",
                    "href": format!("{base}/app?view=workspace"),
                    "view": "workspace",
                    "trigger": "preset"
                },
                {
                    "label": "Tải file CSV mẫu về máy",
                    "href": format!("{base}/api/v1/workspace/sample.csv"),
                    "view": null,
                    "trigger": null
                }
            ],
            "quick_replies": [
                "Nhúng bot lên Website thế nào?",
                "Không có website dùng Zalo / QR sao?",
                "Bảo mật SĐT và duyệt giảm giá sao?"
            ]
        });
    }

    if q.contains("bao mat")
        || q.contains("sdt")
        || q.contains("giam gia")
        || q.contains("duyet")
        || q.contains("hitl")
        || q.contains("an toan")
    {
        return json!({
            "reply": "Hệ thống bảo vệ chủ shop theo 2 lớp tự động:\n1. Tự ẩn thông tin nhạy cảm (PII): Khi khách gửi SĐT hay Email, bot tự động che trước khi lưu nhật ký và trước khi gửi ra các AI bên ngoài (Gemini/OpenAI).\n2. Chặn AI hứa giảm giá bừa (HITL): Nếu khách xin giảm giá sâu (>10%) hoặc đòi hoàn tiền, bot lịch sự hẹn khách và đẩy phiếu sang mục \"Chờ bạn duyệt\" để chủ shop bấm Đồng ý/Từ chối."
        ,
            "actions": [
                {
                    "label": "Xem Hàng đợi Duyệt lệnh (HITL)",
                    "href": format!("{base}/app?view=workflows"),
                    "view": "workflows",
                    "trigger": null
                },
                {
                    "label": "Thử xin giảm giá trong Khung Chat",
                    "href": format!("{base}/chat"),
                    "view": null,
                    "trigger": null
                }
            ],
            "quick_replies": [
                "Nhúng bot lên Website thế nào?",
                "Không có website dùng Zalo / QR sao?",
                "Kỹ sư nối API / MCP dùng ra sao?"
            ]
        });
    }

    if q.contains("ky su")
        || q.contains("dev")
        || q.contains("mcp")
        || q.contains("claude")
        || q.contains("cursor")
        || q.contains("api")
        || q.contains("local")
        || q.contains("vps")
        || q.contains("cai")
    {
        return json!({
            "reply": format!(
                "Cho đội Kỹ sư & CTO:\n1. Cắm API nội bộ trong 1 Click: Vào mục \"Cắm Claude / Cursor (MCP)\", bấm nút mẫu có sẵn (GitHub / Order Check / CRM) hoặc dán URL REST bất kỳ có biến {{id}} → tự xuất thành MCP 2025-03-26 Tool.\n2. Bảo mật sẵn sàng production: Có sẵn SSRF Guard (chặn 127.0.0.1/IP nội bộ), 3 cấp RBAC, HITL Approval, PII Masking và Audit SHA-256 chỉ trong ~2 MB RAM.\n3. Endpoint MCP HTTP trực tiếp: {base}/mcp"
            ),
            "actions": [
                {
                    "label": "Mở REST-to-MCP Studio",
                    "href": format!("{base}/app?view=mcp"),
                    "view": "mcp",
                    "trigger": null
                },
                {
                    "label": "Xem Tài liệu Cài máy & Docker/VPS",
                    "href": format!("{base}/docs#step-2"),
                    "view": null,
                    "trigger": null
                }
            ],
            "quick_replies": [
                "Nhúng bot lên Website thế nào?",
                "Không có website dùng Zalo / QR sao?",
                "Bắt đầu nhanh trong 3 Click"
            ]
        });
    }

    json!({
        "reply": "Chào bạn! Bạn chỉ mất đúng 3 Click để đưa Trợ lý Shop vào chạy thật:\n• Click 1: Chọn 1 Bộ mẫu ngành (Thời trang, Cà phê, Spa hoặc B2B).\n• Click 2: Chọn nơi khách sẽ chat — Website (copy 1 dòng script bong bóng chat) HOẶC Zalo/Facebook/QR tại quầy.\n• Click 3: Bấm \"Thử chat\" hoặc \"Xem thử Bong bóng Chat\" ngay góc phải để kiểm tra."
        ,
        "actions": [
            {
                "label": "Bắt đầu Thiết lập 3 Click →",
                "href": format!("{base}/app?view=workspace"),
                "view": "workspace",
                "trigger": "preset"
            },
            {
                "label": "Xem thử Bong bóng Chat ngay",
                "href": "#",
                "view": null,
                "trigger": "preview-widget"
            }
        ],
        "quick_replies": [
            "Nhúng bot lên Website thế nào?",
            "Không có website dùng Zalo / QR sao?",
            "Cách thêm sản phẩm không cần gõ?",
            "Bảo mật SĐT và duyệt giảm giá sao?",
            "Kỹ sư nối API / MCP dùng ra sao?"
        ]
    })
}

/// Build an installable WordPress plugin `.zip` (PKZIP Store + CRC-32, zero external deps).
pub fn build_wordpress_plugin_zip(base_url: &str, shop_name: &str) -> Vec<u8> {
    let clean_base = base_url
        .trim_end_matches('/')
        .replace(['\'', '"', '<', '>'], "");
    let clean_shop = shop_name.replace(['\'', '"', '<', '>'], "");
    let default_label = if clean_shop.is_empty() {
        "Chat với Shop".to_string()
    } else {
        format!("Chat · {clean_shop}")
    };

    let plugin_php = format!(
        r#"<?php
/**
 * Plugin Name: AgentMesh AI Chat & Đặt Hàng
 * Description: Nhúng Bong bóng Chat AI tư vấn giá, tồn kho, tự ẩn SĐT và nhận đơn hàng trực tiếp trên WordPress / WooCommerce.
 * Version: 1.0.0
 * Author: AgentMesh-RS
 * License: MIT
 */
if (!defined('ABSPATH')) {{ exit; }}

function agentmesh_chat_defaults() {{
    return array(
        'enabled' => '1',
        'base_url' => '{clean_base}',
        'label' => '{default_label}',
    );
}}

add_action('wp_footer', function() {{
    $d = agentmesh_chat_defaults();
    $enabled = get_option('agentmesh_chat_enabled', $d['enabled']);
    if ($enabled !== '1') {{ return; }}
    $base = rtrim(get_option('agentmesh_chat_base_url', $d['base_url']), '/');
    $label = get_option('agentmesh_chat_label', $d['label']);
    echo '<script src="' . esc_url($base . '/widget.js') . '" data-label="' . esc_attr($label) . '" defer></script>' . "\n";
}});

add_action('admin_menu', function() {{
    add_options_page('AgentMesh Chat', 'AgentMesh Chat', 'manage_options', 'agentmesh-chat', 'agentmesh_chat_settings_page');
}});

add_action('admin_init', function() {{
    register_setting('agentmesh_chat_group', 'agentmesh_chat_enabled');
    register_setting('agentmesh_chat_group', 'agentmesh_chat_base_url');
    register_setting('agentmesh_chat_group', 'agentmesh_chat_label');
}});

function agentmesh_chat_settings_page() {{
    $d = agentmesh_chat_defaults();
    $enabled = get_option('agentmesh_chat_enabled', $d['enabled']);
    $base = get_option('agentmesh_chat_base_url', $d['base_url']);
    $label = get_option('agentmesh_chat_label', $d['label']);
    echo '<div class="wrap"><h1>Cài đặt Bong bóng Chat AI (AgentMesh-RS)</h1><form method="post" action="options.php">';
    settings_fields('agentmesh_chat_group');
    echo '<table class="form-table">';
    echo '<tr><th>Bật Bong bóng Chat</th><td><label><input type="checkbox" name="agentmesh_chat_enabled" value="1" ' . checked('1', $enabled, false) . '/> Hiển thị trên website</label></td></tr>';
    echo '<tr><th>Link Server AgentMesh</th><td><input type="url" name="agentmesh_chat_base_url" value="' . esc_attr($base) . '" class="regular-text" /></td></tr>';
    echo '<tr><th>Chữ trên nút Chat</th><td><input type="text" name="agentmesh_chat_label" value="' . esc_attr($label) . '" class="regular-text" /></td></tr>';
    echo '</table>';
    submit_button('Lưu cài đặt');
    echo '</form></div>';
}}
"#
    );

    let readme_txt = format!(
        "=== AgentMesh AI Chat & Đặt Hàng ===\nRequires at least: 5.8\nTested up to: 6.7\nLicense: MIT\n\nHướng dẫn cài đặt (không cần biết code):\n1. Vào WordPress Admin -> Plugin -> Cài mới -> Tải plugin lên (Upload Plugin).\n2. Chọn file agentmesh-chat-wordpress.zip và bấm Cài đặt ngay -> Kích hoạt (Activate).\n3. Bong bóng chat của {clean_shop} sẽ tự động hiện góc dưới bên phải website!\n4. Chỉnh chữ nút hoặc tắt/bật tại: Cài đặt -> AgentMesh Chat.\n"
    );

    zip_store_archive(&[
        ("agentmesh-chat/agentmesh-chat.php", plugin_php.as_bytes()),
        ("agentmesh-chat/readme.txt", readme_txt.as_bytes()),
    ])
}

fn mask_secret_hint(tok: &str) -> String {
    if tok.len() >= 8 {
        format!("{}...{}", &tok[..4], &tok[tok.len() - 4..])
    } else if tok.is_empty() {
        String::new()
    } else {
        "****".into()
    }
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
        }
    }
    !crc
}

fn zip_store_archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();

    for &(name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32_ieee(data);
        let size = data.len() as u32;
        let offset = out.len() as u32;

        // Local File Header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0x0800u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0x5421u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central Directory File Header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&0x0314u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0x0800u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x5421u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x81a4_0000u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    let count = entries.len() as u16;
    out.extend_from_slice(&central);

    // End of Central Directory Record
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}
