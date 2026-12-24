//! Real Business Workspace Store: Persistent CSV Catalog, Vietnamese Presets,
//! Dynamic REST-to-MCP Tool Studio (SSRF-guarded), and BYOK LLM Gateway.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use chrono::Utc;
use hmac::{Hmac, Mac};
use parking_lot::RwLock;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use url::{form_urlencoded, Url};

use crate::adapters::rag::{fold_vietnamese, KnowledgeDoc};
use crate::kernel::vault::SecretVault;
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
    #[serde(default)]
    pub image_url: String,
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
    #[serde(default = "default_preset_id")]
    pub active_preset: String,
}

fn default_preset_id() -> String {
    "fashion_shop".into()
}

impl Default for ShopProfile {
    fn default() -> Self {
        Self {
            shop_name: "Shop Thời Trang Nắng".into(),
            tagline: "Tư vấn giá, size & tồn kho tức thì".into(),
            hotline: "0909 888 123".into(),
            greeting: "Xin chào! Mình là Trợ lý AI của Shop Thời Trang Nắng. Bạn cần hỏi giá sản phẩm, chọn size, hay chính sách đổi trả & freeship ạ?".into(),
            accent_color: "#0284c7".into(),
            active_preset: default_preset_id(),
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
    #[serde(default)]
    pub channel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct AdminAuthConfig {
    #[serde(default)]
    password_salt_hex: String,
    #[serde(default)]
    password_hash_hex: String,
    #[serde(default)]
    session_secret_hex: String,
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
pub struct MediaAttachment {
    pub title: String,
    pub url: String,
    pub caption: String,
    pub kind: String,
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
    #[serde(default)]
    pub attachments: Vec<MediaAttachment>,
}

#[derive(Debug)]
pub struct WorkspaceStore {
    data_dir: Option<PathBuf>,
    vault: Arc<SecretVault>,
    catalog: RwLock<Vec<CatalogItem>>,
    custom_tools: RwLock<Vec<CustomHttpTool>>,
    llm_config: RwLock<LlmConfig>,
    profile: RwLock<ShopProfile>,
    orders: RwLock<Vec<CustomerOrder>>,
    chat_logs: RwLock<Vec<ChatLogEntry>>,
    zalo_config: RwLock<ZaloConfig>,
    telegram_config: RwLock<TelegramConfig>,
    facebook_config: RwLock<FacebookConfig>,
    auth_config: RwLock<AdminAuthConfig>,
    env_admin_password: Option<String>,
    media_cache: RwLock<HashMap<String, (String, Vec<u8>)>>,
    http: reqwest::Client,
}

impl WorkspaceStore {
    pub fn new(data_dir: Option<&str>) -> Self {
        Self::with_vault(
            data_dir,
            Arc::new(SecretVault::from_passphrase("agentmesh-workspace-default")),
        )
    }

    pub fn with_vault(data_dir: Option<&str>, vault: Arc<SecretVault>) -> Self {
        let dir = data_dir.map(PathBuf::from);
        if let Some(ref d) = dir {
            let _ = fs::create_dir_all(d);
            let _ = fs::create_dir_all(d.join("uploads"));
        }

        let mut catalog = dir
            .as_ref()
            .and_then(|d| load_json::<Vec<CatalogItem>>(&d.join("catalog.json")))
            .unwrap_or_else(default_fashion_catalog);
        for item in &mut catalog {
            if item.image_url.trim().is_empty() {
                if let Some(slug) = default_preset_slug_for_sku(&item.sku) {
                    item.image_url = format!("/api/v1/media/preset/{slug}.svg");
                }
            }
        }

        let custom_tools = dir
            .as_ref()
            .and_then(|d| load_json::<Vec<CustomHttpTool>>(&d.join("custom_tools.json")))
            .unwrap_or_default();

        let mut llm_config = dir
            .as_ref()
            .and_then(|d| load_json::<LlmConfig>(&d.join("llm_config.json")))
            .unwrap_or_default();
        if let Some(k) = llm_config.api_key.take() {
            let plain = vault.open_string(&k);
            llm_config.api_key = (!plain.trim().is_empty()).then_some(plain);
        }

        let profile = dir
            .as_ref()
            .and_then(|d| load_json::<ShopProfile>(&d.join("shop_profile.json")))
            .unwrap_or_default();

        let mut orders = dir
            .as_ref()
            .and_then(|d| load_json::<Vec<CustomerOrder>>(&d.join("orders.json")))
            .unwrap_or_default();
        // Earlier versions reused the list length. Preserve the newest match for
        // old links and give each older duplicate a stable, addressable suffix.
        let mut reserved: HashSet<_> = orders.iter().map(|o| o.order_id.clone()).collect();
        if reserved.len() < orders.len() {
            let mut seen = HashSet::new();
            for order in &mut orders {
                if seen.insert(order.order_id.clone()) {
                    continue;
                }
                let mut suffix = 2;
                loop {
                    let id = format!("{}-{suffix}", order.order_id);
                    if reserved.insert(id.clone()) {
                        order.order_id = id;
                        break;
                    }
                    suffix += 1;
                }
            }
        }

        let chat_logs = dir
            .as_ref()
            .and_then(|d| load_json::<Vec<ChatLogEntry>>(&d.join("chat_logs.json")))
            .unwrap_or_default();

        let mut zalo_config = dir
            .as_ref()
            .and_then(|d| load_json::<ZaloConfig>(&d.join("zalo_config.json")))
            .unwrap_or_default();
        if let Some(v) = zalo_config.access_token.take() {
            let plain = vault.open_string(&v);
            zalo_config.access_token = (!plain.trim().is_empty()).then_some(plain);
        }
        if let Some(v) = zalo_config.secret_key.take() {
            let plain = vault.open_string(&v);
            zalo_config.secret_key = (!plain.trim().is_empty()).then_some(plain);
        }

        let mut telegram_config = dir
            .as_ref()
            .and_then(|d| load_json::<TelegramConfig>(&d.join("telegram_config.json")))
            .unwrap_or_default();
        if let Some(v) = telegram_config.bot_token.take() {
            let plain = vault.open_string(&v);
            telegram_config.bot_token = (!plain.trim().is_empty()).then_some(plain);
        }
        if !telegram_config.secret_token.trim().is_empty() {
            let plain = vault.open_string(&telegram_config.secret_token);
            if !plain.is_empty() {
                telegram_config.secret_token = plain;
            }
        }

        let mut facebook_config = dir
            .as_ref()
            .and_then(|d| load_json::<FacebookConfig>(&d.join("facebook_config.json")))
            .unwrap_or_default();
        if let Some(v) = facebook_config.page_access_token.take() {
            let plain = vault.open_string(&v);
            facebook_config.page_access_token = (!plain.trim().is_empty()).then_some(plain);
        }
        if let Some(v) = facebook_config.app_secret.take() {
            let plain = vault.open_string(&v);
            facebook_config.app_secret = (!plain.trim().is_empty()).then_some(plain);
        }

        let mut auth_config = dir
            .as_ref()
            .and_then(|d| load_json::<AdminAuthConfig>(&d.join("auth_config.json")))
            .unwrap_or_default();
        if auth_config.session_secret_hex.is_empty() {
            let mut raw = [0_u8; 32];
            rand::thread_rng().fill_bytes(&mut raw);
            auth_config.session_secret_hex = hex::encode(raw);
        }
        let env_admin_password = std::env::var("AGENTMESH_ADMIN_PASSWORD")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();

        Self {
            data_dir: dir,
            vault,
            catalog: RwLock::new(catalog),
            custom_tools: RwLock::new(custom_tools),
            llm_config: RwLock::new(llm_config),
            profile: RwLock::new(profile),
            orders: RwLock::new(orders),
            chat_logs: RwLock::new(chat_logs),
            zalo_config: RwLock::new(zalo_config),
            telegram_config: RwLock::new(telegram_config),
            facebook_config: RwLock::new(facebook_config),
            auth_config: RwLock::new(auth_config),
            env_admin_password,
            media_cache: RwLock::new(HashMap::new()),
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
        let parsed = parse_catalog_csv(csv)?;
        let count = parsed.len();
        let mut catalog = self.catalog.write();
        let mut indexes: HashMap<_, _> = catalog
            .iter()
            .enumerate()
            .map(|(i, item)| (item.sku.to_ascii_lowercase(), i))
            .collect();
        for item in parsed {
            let key = item.sku.to_ascii_lowercase();
            if let Some(&i) = indexes.get(&key) {
                catalog[i] = item;
            } else {
                indexes.insert(key, catalog.len());
                catalog.push(item);
            }
        }
        self.persist_json("catalog.json", &*catalog);
        Ok(count)
    }

    pub fn add_single_item(&self, mut item: CatalogItem) -> CatalogItem {
        let mut guard = self.catalog.write();
        if item.sku.trim().is_empty() {
            let mut number = guard.len() + 1;
            loop {
                item.sku = format!("SP-{number:02}");
                if !guard
                    .iter()
                    .any(|existing| existing.sku.eq_ignore_ascii_case(&item.sku))
                {
                    break;
                }
                number += 1;
            }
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
        item.image_url = item.image_url.trim().to_string();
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
        {
            let mut guard = self.profile.write();
            if next.active_preset.trim().is_empty() {
                next.active_preset = if guard.active_preset.trim().is_empty() {
                    default_preset_id()
                } else {
                    guard.active_preset.clone()
                };
            } else {
                next.active_preset = next.active_preset.trim().to_string();
            }
            *guard = next.clone();
        }
        self.persist_json("shop_profile.json", &next);
        next
    }

    pub fn patch_profile(&self, patch: &Value) -> ShopProfile {
        let next = {
            let mut guard = self.profile.write();
            let prev = guard.clone();

            let shop_name = match patch.get("shop_name").and_then(|v| v.as_str()) {
                Some(s) => {
                    let t = s.trim();
                    if t.is_empty() {
                        "Cửa hàng của bạn".to_string()
                    } else {
                        t.to_string()
                    }
                }
                None => prev.shop_name.clone(),
            };

            let tagline = match patch.get("tagline").and_then(|v| v.as_str()) {
                Some(s) => s.trim().to_string(),
                None => prev.tagline.clone(),
            };

            let hotline = match patch.get("hotline").and_then(|v| v.as_str()) {
                Some(s) => s.trim().to_string(),
                None => prev.hotline.clone(),
            };

            let mut greeting = match patch.get("greeting") {
                None | Some(Value::Null) => prev.greeting.clone(),
                Some(v) => {
                    let s = v.as_str().unwrap_or("").trim();
                    if s.is_empty() {
                        format!(
                            "Xin chào! Mình là Trợ lý AI của {}. Mình có thể hỗ trợ báo giá, kiểm tra tồn kho và đặt hàng nhanh cho bạn ạ!",
                            shop_name
                        )
                    } else {
                        s.to_string()
                    }
                }
            };

            // Keep auto/preset greeting in sync when shop_name changes while greeting was preserved unchanged
            if shop_name != prev.shop_name
                && !prev.shop_name.is_empty()
                && greeting == prev.greeting
                && greeting.contains(&prev.shop_name)
            {
                greeting = greeting.replace(&prev.shop_name, &shop_name);
            }

            let accent_color = match patch.get("accent_color").and_then(|v| v.as_str()) {
                Some(s) if s.starts_with('#') && s.len() <= 16 => s.to_string(),
                _ => {
                    if prev.accent_color.starts_with('#') && prev.accent_color.len() <= 16 {
                        prev.accent_color.clone()
                    } else {
                        "#0284c7".to_string()
                    }
                }
            };

            let active_preset = match patch.get("active_preset").and_then(|v| v.as_str()) {
                Some(s) if !s.trim().is_empty() => s.trim().to_string(),
                _ => {
                    if prev.active_preset.trim().is_empty() {
                        default_preset_id()
                    } else {
                        prev.active_preset.clone()
                    }
                }
            };

            let updated = ShopProfile {
                shop_name,
                tagline,
                hotline,
                greeting,
                accent_color,
                active_preset,
            };
            *guard = updated.clone();
            updated
        };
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

    pub fn update_catalog_item_image(&self, sku: &str, image_url: &str) -> Option<CatalogItem> {
        let mut guard = self.catalog.write();
        let found = guard.iter_mut().find(|c| c.sku.eq_ignore_ascii_case(sku))?;
        found.image_url = image_url.trim().to_string();
        let cloned = found.clone();
        self.persist_json("catalog.json", &*guard);
        Some(cloned)
    }

    pub fn update_catalog_item(&self, sku: &str, patch: &Value) -> Option<CatalogItem> {
        let mut guard = self.catalog.write();
        let found = guard.iter_mut().find(|c| c.sku.eq_ignore_ascii_case(sku))?;
        if let Some(name) = patch.get("name").and_then(|v| v.as_str()) {
            if !name.trim().is_empty() {
                found.name = name.trim().to_string();
            }
        }
        if let Some(price) = patch.get("price_vnd").and_then(|v| v.as_u64()) {
            found.price_vnd = price;
        }
        if let Some(stock) = patch.get("stock").and_then(|v| v.as_u64()) {
            found.stock = stock.min(u32::MAX as u64) as u32;
        }
        if let Some(cat) = patch.get("category").and_then(|v| v.as_str()) {
            if !cat.trim().is_empty() {
                found.category = cat.trim().to_string();
            }
        }
        if let Some(notes) = patch.get("notes").and_then(|v| v.as_str()) {
            found.notes = notes.trim().to_string();
        }
        if let Some(img) = patch.get("image_url").and_then(|v| v.as_str()) {
            found.image_url = img.trim().to_string();
        }
        let cloned = found.clone();
        self.persist_json("catalog.json", &*guard);
        Some(cloned)
    }

    pub fn delete_order(&self, order_id: &str) -> bool {
        let mut orders = self.orders.write();
        let before = orders.len();
        orders.retain(|o| o.order_id != order_id);
        if orders.len() < before {
            self.persist_json("orders.json", &*orders);
            true
        } else {
            false
        }
    }

    pub fn orders_csv(&self) -> String {
        let orders = self.orders.read();
        let mut out = String::from(
            "\u{FEFF}order_id,created_at,customer_name,phone,sku,product_name,quantity,price_vnd,status,note\n",
        );
        for o in orders.iter() {
            let esc_csv = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{}\n",
                esc_csv(&o.order_id),
                esc_csv(&o.created_at),
                esc_csv(&o.customer_name),
                esc_csv(&o.phone),
                esc_csv(&o.sku),
                esc_csv(&o.product_name),
                o.quantity,
                o.price_vnd,
                esc_csv(&o.status),
                esc_csv(&o.note)
            ));
        }
        out
    }

    pub fn auth_status(&self) -> Value {
        let cfg = self.auth_config.read();
        let source = if self.env_admin_password.is_some() {
            "env"
        } else if !cfg.password_hash_hex.is_empty() {
            "config"
        } else {
            "disabled"
        };
        json!({
            "enabled": source != "disabled",
            "source": source,
            "session_ttl_hours": 12
        })
    }

    pub fn auth_required(&self) -> bool {
        self.env_admin_password.is_some() || !self.auth_config.read().password_hash_hex.is_empty()
    }

    pub fn set_admin_password(&self, new_password: &str) -> MeshResult<()> {
        let trimmed = new_password.trim();
        if trimmed.len() < 6 {
            return Err(MeshError::Validation(
                "Mật khẩu quản trị phải dài tối thiểu 6 ký tự".into(),
            ));
        }
        let mut salt = [0_u8; 16];
        rand::thread_rng().fill_bytes(&mut salt);
        let salt_hex = hex::encode(salt);
        let hash_hex = hash_password_salted(&salt_hex, trimmed);
        let mut cfg = self.auth_config.write();
        cfg.password_salt_hex = salt_hex;
        cfg.password_hash_hex = hash_hex;
        self.persist_json("auth_config.json", &*cfg);
        Ok(())
    }

    pub fn clear_admin_password(&self) -> MeshResult<()> {
        if self.env_admin_password.is_some() {
            return Err(MeshError::Validation(
                "Đang đặt AGENTMESH_ADMIN_PASSWORD qua biến môi trường, không thể xóa từ giao diện"
                    .into(),
            ));
        }
        let mut cfg = self.auth_config.write();
        cfg.password_salt_hex.clear();
        cfg.password_hash_hex.clear();
        self.persist_json("auth_config.json", &*cfg);
        Ok(())
    }

    pub fn verify_admin_password(&self, candidate: &str) -> bool {
        if let Some(ref env_pw) = self.env_admin_password {
            return constant_time_eq(candidate.trim(), env_pw.trim());
        }
        let cfg = self.auth_config.read();
        if cfg.password_hash_hex.is_empty() || cfg.password_salt_hex.is_empty() {
            return true;
        }
        let computed = hash_password_salted(&cfg.password_salt_hex, candidate.trim());
        constant_time_eq(&computed, &cfg.password_hash_hex)
    }

    pub fn issue_session_token(&self) -> String {
        let cfg = self.auth_config.read();
        let exp = Utc::now().timestamp() + 12 * 3600;
        let payload = format!("admin:{exp}");
        let sig = sign_hmac_hex(&cfg.session_secret_hex, &payload);
        format!("{exp}.{sig}")
    }

    pub fn verify_session_token(&self, token: &str) -> bool {
        let Some((exp_str, sig)) = token.trim().split_once('.') else {
            return false;
        };
        let Ok(exp) = exp_str.parse::<i64>() else {
            return false;
        };
        if Utc::now().timestamp() > exp {
            return false;
        }
        let cfg = self.auth_config.read();
        let payload = format!("admin:{exp}");
        let expected = sign_hmac_hex(&cfg.session_secret_hex, &payload);
        constant_time_eq(sig, &expected)
    }

    pub fn save_uploaded_media(
        &self,
        filename: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> MeshResult<(String, String)> {
        if bytes.is_empty() {
            return Err(MeshError::Validation("Uploaded image file is empty".into()));
        }
        if bytes.len() > 3 * 1024 * 1024 {
            return Err(MeshError::Validation(
                "Uploaded image exceeds 3 MB limit".into(),
            ));
        }

        let (ext, norm_mime) =
            detect_safe_image_type(bytes, filename, content_type).ok_or_else(|| {
                MeshError::Validation(
                    "Unsupported or unsafe image format (allowed: PNG, JPG, WEBP, GIF, clean SVG)"
                        .into(),
                )
            })?;

        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hasher.update(Utc::now().timestamp_nanos_opt().unwrap_or(0).to_le_bytes());
        let hash_hex = hex::encode(hasher.finalize());
        let file_id = format!("img-{}.{}", &hash_hex[..16], ext);

        self.media_cache
            .write()
            .insert(file_id.clone(), (norm_mime.clone(), bytes.to_vec()));

        if let Some(ref d) = self.data_dir {
            let uploads = d.join("uploads");
            let _ = fs::create_dir_all(&uploads);
            let _ = fs::write(uploads.join(&file_id), bytes);
        }

        Ok((file_id, norm_mime))
    }

    pub fn save_uploaded_media_base64(
        &self,
        filename: &str,
        content_type: &str,
        data_base64: &str,
    ) -> MeshResult<(String, String, usize)> {
        let trimmed = data_base64.trim();
        let raw_b64 = trimmed
            .split_once(";base64,")
            .map(|(_, b)| b.trim())
            .unwrap_or(trimmed);
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(raw_b64)
            .map_err(|e| MeshError::Validation(format!("Invalid base64 image data: {e}")))?;
        let len = decoded.len();
        let (file_id, norm_mime) = self.save_uploaded_media(filename, content_type, &decoded)?;
        Ok((file_id, norm_mime, len))
    }

    pub fn get_uploaded_media(&self, file_id: &str) -> Option<(String, Vec<u8>)> {
        let valid = !file_id.is_empty()
            && file_id.len() <= 80
            && !file_id.contains("..")
            && file_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_');
        if !valid {
            return None;
        }
        if let Some(hit) = self.media_cache.read().get(file_id).cloned() {
            return Some(hit);
        }
        let d = self.data_dir.as_ref()?;
        let bytes = fs::read(d.join("uploads").join(file_id)).ok()?;
        let (_, mime) = detect_safe_image_type(&bytes, file_id, "")?;
        Some((mime, bytes))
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
        let clamped_qty = quantity.clamp(1, 999);
        let order_id = loop {
            let id = format!("DH-{:016X}", rand::thread_rng().next_u64());
            if !orders.iter().any(|order| order.order_id == id) {
                break id;
            }
        };
        let order = CustomerOrder {
            order_id,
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
            price_vnd: prod
                .as_ref()
                .map(|p| p.price_vnd)
                .unwrap_or(0)
                .saturating_mul(clamped_qty as u64),
            quantity: clamped_qty,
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
                    active_preset: "coffee_shop".into(),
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
                    active_preset: "spa_clinic".into(),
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
                    active_preset: "b2b_enterprise".into(),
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
        let mut docs = self
            .data_dir
            .as_ref()
            .and_then(|d| load_json::<Vec<KnowledgeDoc>>(&d.join("kb_docs.json")))?;
        for doc in &mut docs {
            if doc.image_url.trim().is_empty() {
                let slug = match doc.doc_id.as_str() {
                    "SHOP-SIZE-03" => Some("size-chart"),
                    "CAFE-DELIV-01" => Some("cafe-menu"),
                    "SPA-BOOK-01" => Some("spa-guide"),
                    "B2B-SLA-01" => Some("b2b-arch"),
                    _ => None,
                };
                if let Some(s) = slug {
                    doc.image_url = format!("/api/v1/media/preset/{s}.svg");
                }
            }
        }
        if docs.iter().any(|d| d.doc_id == "SHOP-SHIP-01")
            && !docs.iter().any(|d| d.doc_id == "SHOP-SIZE-03")
        {
            if let Some(size_doc) = fashion_docs("acme-enterprise")
                .into_iter()
                .find(|d| d.doc_id == "SHOP-SIZE-03")
            {
                docs.push(size_doc);
            }
        }
        Some(docs)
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
        LlmConfigPublic {
            provider: cfg.provider.clone(),
            base_url: cfg.base_url.clone(),
            model: cfg.model.clone(),
            has_api_key: !key.is_empty(),
            api_key_hint: mask_secret_hint(key),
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
        let sealed = LlmConfig {
            provider: guard.provider.clone(),
            base_url: guard.base_url.clone(),
            model: guard.model.clone(),
            api_key: guard.api_key.as_deref().map(|s| self.vault.seal_string(s)),
        };
        self.persist_json("llm_config.json", &sealed);
        drop(guard);
        self.get_llm_public()
    }

    pub fn get_zalo_public(&self) -> ZaloConfigPublic {
        let cfg = self.zalo_config.read();
        let tok = cfg.access_token.as_deref().unwrap_or("");
        ZaloConfigPublic {
            oa_id: cfg.oa_id.clone(),
            has_access_token: !tok.is_empty(),
            token_hint: mask_secret_hint(tok),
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
        let sealed = ZaloConfig {
            oa_id: guard.oa_id.clone(),
            access_token: guard
                .access_token
                .as_deref()
                .map(|s| self.vault.seal_string(s)),
            secret_key: guard
                .secret_key
                .as_deref()
                .map(|s| self.vault.seal_string(s)),
            auto_reply: guard.auto_reply,
        };
        self.persist_json("zalo_config.json", &sealed);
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

    pub async fn send_zalo_oa_reply(
        &self,
        user_id: &str,
        text: &str,
        image_url: Option<&str>,
    ) -> Result<Value, String> {
        let cfg = self.zalo_config.read().clone();
        let clean_img = image_url.filter(|u| !u.trim().is_empty());
        let Some(token) = cfg.access_token.filter(|t| !t.trim().is_empty()) else {
            return Ok(json!({
                "delivered": false,
                "mode": "dry_run_no_token",
                "attached_image": clean_img
            }));
        };
        if !cfg.auto_reply || user_id.trim().is_empty() {
            return Ok(json!({
                "delivered": false,
                "mode": "auto_reply_disabled",
                "attached_image": clean_img
            }));
        }
        let message_body = if let Some(img) = clean_img.filter(|u| u.starts_with("https://")) {
            json!({
                "text": text,
                "attachment": {
                    "type": "template",
                    "payload": {
                        "template_type": "media",
                        "elements": [{
                            "media_type": "image",
                            "url": img
                        }]
                    }
                }
            })
        } else {
            json!({ "text": text })
        };
        let resp = self
            .http
            .post("https://openapi.zalo.me/v3.0/oa/message/cs")
            .header("access_token", token)
            .json(&json!({
                "recipient": { "user_id": user_id },
                "message": message_body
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
            "attached_image": clean_img,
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
        let sealed = TelegramConfig {
            bot_token: guard
                .bot_token
                .as_deref()
                .map(|s| self.vault.seal_string(s)),
            bot_username: guard.bot_username.clone(),
            secret_token: self.vault.seal_string(&guard.secret_token),
            auto_reply: guard.auto_reply,
        };
        self.persist_json("telegram_config.json", &sealed);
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

    pub async fn send_telegram_reply(
        &self,
        chat_id: i64,
        text: &str,
        photo_url: Option<&str>,
    ) -> Result<Value, String> {
        let cfg = self.telegram_config.read().clone();
        let clean_photo = photo_url.filter(|u| !u.trim().is_empty());
        let Some(token) = cfg.bot_token.filter(|t| !t.trim().is_empty()) else {
            return Ok(json!({
                "delivered": false,
                "mode": "dry_run_no_token",
                "attached_photo": clean_photo
            }));
        };
        if !cfg.auto_reply || chat_id == 0 {
            return Ok(json!({
                "delivered": false,
                "mode": "auto_reply_disabled",
                "attached_photo": clean_photo
            }));
        }
        if let Some(p_url) = clean_photo.filter(|u| is_raster_https_url(u)) {
            if text.chars().count() <= 1000 {
                let photo_ep = format!("https://api.telegram.org/bot{token}/sendPhoto");
                if let Ok(resp) = self
                    .http
                    .post(photo_ep)
                    .json(&json!({
                        "chat_id": chat_id,
                        "photo": p_url,
                        "caption": text,
                    }))
                    .send()
                    .await
                {
                    let status = resp.status().as_u16();
                    let body: Value = resp.json().await.unwrap_or_else(|_| json!({}));
                    if body["ok"].as_bool().unwrap_or((200..300).contains(&status)) {
                        return Ok(json!({
                            "delivered": true,
                            "method": "sendPhoto",
                            "attached_photo": p_url,
                            "http_status": status,
                            "telegram_response": body
                        }));
                    }
                }
            }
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
            "method": "sendMessage",
            "attached_photo": clean_photo,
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
        let sealed = FacebookConfig {
            page_id: guard.page_id.clone(),
            page_access_token: guard
                .page_access_token
                .as_deref()
                .map(|s| self.vault.seal_string(s)),
            app_secret: guard
                .app_secret
                .as_deref()
                .map(|s| self.vault.seal_string(s)),
            verify_token: guard.verify_token.clone(),
            auto_reply: guard.auto_reply,
        };
        self.persist_json("facebook_config.json", &sealed);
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

    pub async fn send_facebook_reply(
        &self,
        psid: &str,
        text: &str,
        image_url: Option<&str>,
        card_title: Option<&str>,
        card_subtitle: Option<&str>,
    ) -> Result<Value, String> {
        let cfg = self.facebook_config.read().clone();
        let clean_img = image_url.filter(|u| !u.trim().is_empty());
        let Some(token) = cfg.page_access_token.filter(|t| !t.trim().is_empty()) else {
            return Ok(json!({
                "delivered": false,
                "mode": "dry_run_no_token",
                "attached_image": clean_img
            }));
        };
        if !cfg.auto_reply || psid.trim().is_empty() {
            return Ok(json!({
                "delivered": false,
                "mode": "auto_reply_disabled",
                "attached_image": clean_img
            }));
        }
        let url = format!("https://graph.facebook.com/v21.0/me/messages?access_token={token}");
        let resp = self
            .http
            .post(&url)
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

        if let Some(img) = clean_img.filter(|u| is_raster_https_url(u)) {
            let title = card_title.unwrap_or("Sản phẩm gợi ý");
            let subtitle = card_subtitle.unwrap_or("Bấm xem chi tiết hoặc đặt hàng ngay");
            let _ = self
                .http
                .post(&url)
                .json(&json!({
                    "messaging_type": "RESPONSE",
                    "recipient": { "id": psid },
                    "message": {
                        "attachment": {
                            "type": "template",
                            "payload": {
                                "template_type": "generic",
                                "elements": [{
                                    "title": title,
                                    "image_url": img,
                                    "subtitle": subtitle
                                }]
                            }
                        }
                    }
                }))
                .send()
                .await;
        }

        Ok(json!({
            "delivered": (200..300).contains(&status),
            "http_status": status,
            "attached_image": clean_img,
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

fn parse_catalog_csv(input: &str) -> MeshResult<Vec<CatalogItem>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(input.trim_start_matches('\u{feff}').as_bytes());
    let mut products = Vec::new();
    let mut first = true;
    for record in reader.records() {
        let record = record.map_err(|e| MeshError::Validation(format!("CSV: {e}")))?;
        if record.len() == 1 && record[0].is_empty() {
            continue;
        }
        let sku = record.get(0).unwrap_or_default();
        if first && sku.eq_ignore_ascii_case("sku") {
            first = false;
            continue;
        }
        first = false;
        let row = record.position().map_or(1, |pos| pos.line());
        let invalid = |detail: &str| MeshError::Validation(format!("CSV dòng {row}: {detail}"));
        let name = record.get(1).unwrap_or_default();
        if sku.is_empty() || name.is_empty() {
            return Err(invalid("cần có SKU và tên sản phẩm"));
        }
        let price = record.get(2).unwrap_or_default();
        let price_vnd =
            parse_catalog_price(price).ok_or_else(|| invalid("giá VND không hợp lệ"))?;
        let stock = match record.get(3) {
            None | Some("") => 10,
            Some(value) => value
                .parse::<u32>()
                .map_err(|_| invalid("số lượng tồn kho không hợp lệ"))?,
        };
        let category = record.get(4).filter(|v| !v.is_empty()).unwrap_or("Chung");
        // Older exports may omit the image column or contain unquoted commas in the note.
        let mut note_fields: Vec<_> = record.iter().skip(5).collect();
        let image_url = match note_fields.last() {
            Some(url)
                if url.starts_with("https://")
                    || url.starts_with("http://")
                    || url.starts_with('/')
                    || (url.is_empty() && note_fields.len() > 1) =>
            {
                note_fields.pop().unwrap_or_default()
            }
            _ => "",
        };
        products.push(CatalogItem {
            sku: sku.to_string(),
            name: name.to_string(),
            price_vnd,
            stock,
            category: category.to_string(),
            notes: note_fields.join(", "),
            image_url: image_url.to_string(),
        });
    }
    if products.is_empty() {
        return Err(MeshError::Validation("CSV chưa có sản phẩm".into()));
    }
    Ok(products)
}

fn parse_catalog_price(input: &str) -> Option<u64> {
    let amount = input.trim_end_matches(['đ', '₫']).trim_end();
    let amount = amount.strip_suffix("VND").unwrap_or(amount).trim_end();
    if amount.bytes().all(|c| c.is_ascii_digit()) {
        return amount.parse().ok();
    }
    let separator = amount.chars().find(|c| !c.is_ascii_digit())?;
    if !matches!(separator, '.' | ',' | ' ') {
        return None;
    }
    let mut groups = amount.split(separator);
    let whole = groups.next()?;
    if !(1..=3).contains(&whole.len()) || !whole.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut price = whole.parse::<u64>().ok()?;
    for group in groups {
        if group.len() != 3 || !group.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        price = price
            .checked_mul(1000)?
            .checked_add(group.parse::<u64>().ok()?)?;
    }
    Some(price)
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
            image_url: "/api/v1/media/preset/polo-01.svg".into(),
        },
        CatalogItem {
            sku: "JEAN-02".into(),
            name: "Quần Jean Slimfit Co Giãn 4 Chiều".into(),
            price_vnd: 450000,
            stock: 19,
            category: "Quần Nam".into(),
            notes: "Size 29-34. Giặt không ra màu, bảo hành đường chỉ.".into(),
            image_url: "/api/v1/media/preset/jean-02.svg".into(),
        },
        CatalogItem {
            sku: "VAY-03".into(),
            name: "Váy Midi Linen Cổ Vuông Mùa Hè".into(),
            price_vnd: 520000,
            stock: 14,
            category: "Thời trang Nữ".into(),
            notes: "Chất linen tưng mềm nhẹ, size S, M, L.".into(),
            image_url: "/api/v1/media/preset/vay-03.svg".into(),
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
            image_url: String::new(),
        },
        KnowledgeDoc {
            doc_id: "SHOP-RET-02".into(),
            title: "Chính sách Đổi trả & Hoàn tiền trong 7 ngày".into(),
            tenant_id: tenant_id.into(),
            allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
            source_uri: "kb://shop/returns.md".into(),
            content: "Hỗ trợ đổi size miễn phí trong 7 ngày nếu sản phẩm còn nguyên tem mác. Mọi yêu cầu hoàn tiền hoặc giảm giá riêng (>10%) cần Quản lý Shop xác nhận duyệt.".into(),
            image_url: String::new(),
        },
        KnowledgeDoc {
            doc_id: "SHOP-SIZE-03".into(),
            title: "Bảng chọn Size Áo Polo & Quần Jean".into(),
            tenant_id: tenant_id.into(),
            allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
            source_uri: "kb://shop/size-chart.md".into(),
            content: "Hướng dẫn chọn size chuẩn theo cân nặng và chiều cao: M (50-60kg), L (61-70kg), XL (71-80kg), 2XL (81-92kg). Xem chi tiết trên ảnh bảng size đính kèm.".into(),
            image_url: "/api/v1/media/preset/size-chart.svg".into(),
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
            image_url: "/api/v1/media/preset/cf-muoi.svg".into(),
        },
        CatalogItem {
            sku: "TS-OLONG".into(),
            name: "Trà Sữa Ô Long Nướng Trân Châu Trắng".into(),
            price_vnd: 45000,
            stock: 85,
            category: "Trà Sữa".into(),
            notes: "Topping thêm trân châu 8.000đ, pudding 10.000đ.".into(),
            image_url: "/api/v1/media/preset/ts-olong.svg".into(),
        },
    ]
}

fn coffee_docs(tenant_id: &str) -> Vec<KnowledgeDoc> {
    vec![KnowledgeDoc {
        doc_id: "CAFE-DELIV-01".into(),
        title: "Menu & Chính sách Giao Đồ Uống Văn Phòng".into(),
        tenant_id: tenant_id.into(),
        allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
        source_uri: "kb://cafe/delivery.md".into(),
        content: "Freeship bán kính 3km cho đơn từ 150.000đ. Đơn văn phòng từ 10 ly tặng 1 ly cùng loại (cần Chủ quán bấm duyệt xuất hóa đơn).".into(),
        image_url: "/api/v1/media/preset/cafe-menu.svg".into(),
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
            image_url: "/api/v1/media/preset/ent-seat-100.svg".into(),
        },
        CatalogItem {
            sku: "SME-STARTER".into(),
            name: "Gói Khởi động Dữ liệu & Chatbot SME".into(),
            price_vnd: 12500000,
            stock: 99,
            category: "SME Package".into(),
            notes: "Bao gồm 26 công cụ MCP & bảo mật ẩn PII.".into(),
            image_url: "/api/v1/media/preset/sme-starter.svg".into(),
        },
    ]
}

fn b2b_docs(tenant_id: &str) -> Vec<KnowledgeDoc> {
    vec![KnowledgeDoc {
        doc_id: "B2B-SLA-01".into(),
        title: "Kiến trúc Triển khai & Chính sách SLA B2B".into(),
        tenant_id: tenant_id.into(),
        allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
        source_uri: "kb://b2b/sla.md".into(),
        content: "Khách hàng Enterprise được hỗ trợ 10% credit nếu sự cố chậm trễ SLA > 12h. Mọi quyết định chiết khấu cần Giám đốc Kinh doanh phê duyệt qua hàng đợi HITL.".into(),
        image_url: "/api/v1/media/preset/b2b-arch.svg".into(),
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
            image_url: "/api/v1/media/preset/spa-skin-01.svg".into(),
        },
        CatalogItem {
            sku: "SPA-MASS-02".into(),
            name: "Massage Cổ Vai Gáy Thảo Dược 45 phút".into(),
            price_vnd: 250000,
            stock: 25,
            category: "Thư giãn".into(),
            notes: "Giảm đau mỏi văn phòng bằng tinh dầu gừng quế ấm.".into(),
            image_url: "/api/v1/media/preset/spa-mass-02.svg".into(),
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
            image_url: "/api/v1/media/preset/spa-guide.svg".into(),
        },
        KnowledgeDoc {
            doc_id: "SPA-VIP-02".into(),
            title: "Chính sách Gói Liệu trình & Giảm giá VIP".into(),
            tenant_id: tenant_id.into(),
            allowed_roles: vec!["research_analyst".into(), "support_agent".into(), "admin".into()],
            source_uri: "kb://spa/vip.md".into(),
            content: "Mua combo 5 buổi tặng 1 buổi. Mọi yêu cầu hoàn tiền hoặc giảm giá thêm (>10%) cần Chủ Spa xác nhận duyệt qua HITL.".into(),
            image_url: String::new(),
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
                    "label": "Mở Tab 4: WordPress Plugin",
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
                "Để gắn Bong bóng Chat góc phải lên website bán hàng (Haravan, Sapo, Shopify, Ladipage hoặc WordPress), bạn KHÔNG cần biết code — chỉ cần bấm Tab 5 (Haravan · Web · MCP), copy đúng 1 dòng dưới đây và dán vào phần Chân trang (Footer / trước </body>):\n\n<script src=\"{base}/widget.js\" data-label=\"Chat với Shop\" defer></script>\n\n• WordPress: Tải Plugin .zip ở Tab 4 hoặc dùng WPCode → Footer.\n• Haravan / Sapo / Shopify: Giao diện → Sửa theme.liquid → dán trước thẻ </body>.\n• Ladipage: Xuất bản → Mã chuyển đổi → Mã trước </body>."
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
    if tok.len() > 8 && tok.is_ascii() {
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

fn default_preset_slug_for_sku(sku: &str) -> Option<&'static str> {
    match sku.trim().to_ascii_uppercase().as_str() {
        "POLO-01" => Some("polo-01"),
        "JEAN-02" => Some("jean-02"),
        "VAY-03" => Some("vay-03"),
        "CF-MUOI" => Some("cf-muoi"),
        "TS-OLONG" => Some("ts-olong"),
        "SPA-SKIN-01" => Some("spa-skin-01"),
        "SPA-MASS-02" => Some("spa-mass-02"),
        "ENT-SEAT-100" => Some("ent-seat-100"),
        "SME-STARTER" => Some("sme-starter"),
        _ => None,
    }
}

fn is_raster_https_url(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    u.starts_with("https://")
        && (u.contains("/uploads/")
            || u.ends_with(".png")
            || u.ends_with(".jpg")
            || u.ends_with(".jpeg")
            || u.ends_with(".webp"))
}

fn detect_safe_image_type(
    bytes: &[u8],
    filename: &str,
    content_type: &str,
) -> Option<(&'static str, String)> {
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(("png", "image/png".into()));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(("jpg", "image/jpeg".into()));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("webp", "image/webp".into()));
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some(("gif", "image/gif".into()));
    }
    let ext_svg = filename.to_ascii_lowercase().ends_with(".svg")
        || content_type.to_ascii_lowercase().contains("svg");
    if ext_svg || bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml") {
        if let Ok(txt) = std::str::from_utf8(bytes) {
            let low = txt.to_ascii_lowercase();
            let decoded_low = decode_xml_entities(&low).to_ascii_lowercase();
            let compact: String = decoded_low
                .chars()
                .filter(|c| !c.is_ascii_control() && !c.is_ascii_whitespace())
                .collect();
            let forbidden_tokens = [
                "<!doctype",
                "<!entity",
                "javascript:",
                "vbscript:",
                "data:text/html",
                "data:application/",
                "data:image/svg",
                "@import",
                "expression(",
            ];
            let has_forbidden = forbidden_tokens
                .iter()
                .any(|tok| low.contains(tok) || decoded_low.contains(tok) || compact.contains(tok))
                || has_forbidden_svg_tag(&low)
                || has_forbidden_svg_tag(&decoded_low);
            let has_event_handler =
                has_svg_event_handler(&low) || has_svg_event_handler(&decoded_low);
            if low.contains("<svg") && !has_forbidden && !has_event_handler {
                return Some(("svg", "image/svg+xml".into()));
            }
        }
    }
    None
}

fn decode_xml_entities(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if i + 2 < bytes.len() && bytes[i + 1] == b'#' {
                let mut j = i + 2;
                let (radix, start) = if j < bytes.len() && (bytes[j] == b'x' || bytes[j] == b'X') {
                    j += 1;
                    (16u32, j)
                } else {
                    (10u32, j)
                };
                while j < bytes.len()
                    && j - start < 7
                    && ((radix == 16 && bytes[j].is_ascii_hexdigit())
                        || (radix == 10 && bytes[j].is_ascii_digit()))
                {
                    j += 1;
                }
                if j > start {
                    if let Ok(code) = u32::from_str_radix(&input[start..j], radix) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                            if j < bytes.len() && bytes[j] == b';' {
                                j += 1;
                            }
                            i = j;
                            continue;
                        }
                    }
                }
            } else {
                let rest = &input[i..];
                let named = [
                    ("&colon;", ':'),
                    ("&tab;", '\t'),
                    ("&newline;", '\n'),
                    ("&lt;", '<'),
                    ("&gt;", '>'),
                    ("&quot;", '"'),
                    ("&apos;", '\''),
                ];
                let mut matched = false;
                for (pat, ch) in named {
                    if rest.starts_with(pat) {
                        out.push(ch);
                        i += pat.len();
                        matched = true;
                        break;
                    }
                }
                if matched {
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn has_forbidden_svg_tag(low_svg: &str) -> bool {
    const FORBIDDEN_TAGS: &[&str] = &[
        "script",
        "foreignobject",
        "iframe",
        "object",
        "embed",
        "animate",
        "animatemotion",
        "animatetransform",
        "set",
        "handler",
        "listener",
        "feimage",
    ];
    let bytes = low_svg.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let mut j = i + 1;
            while j < bytes.len() && (bytes[j].is_ascii_whitespace() || bytes[j] == b'/') {
                j += 1;
            }
            let start = j;
            while j < bytes.len()
                && (bytes[j].is_ascii_alphanumeric()
                    || bytes[j] == b':'
                    || bytes[j] == b'-'
                    || bytes[j] == b'_')
            {
                j += 1;
            }
            if j > start {
                let raw_tag = &low_svg[start..j];
                let local = raw_tag.rsplit(':').next().unwrap_or(raw_tag);
                if FORBIDDEN_TAGS.contains(&local) {
                    return true;
                }
            }
            i = j;
            continue;
        }
        i += 1;
    }
    false
}

fn has_svg_event_handler(low_svg: &str) -> bool {
    let bytes = low_svg.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        let prev_ok = i == 0
            || bytes[i - 1].is_ascii_whitespace()
            || bytes[i - 1] == b'<'
            || bytes[i - 1] == b'/'
            || bytes[i - 1] == b'"'
            || bytes[i - 1] == b'\'';
        if prev_ok && bytes[i] == b'o' && bytes[i + 1] == b'n' && bytes[i + 2].is_ascii_alphabetic()
        {
            let mut j = i + 2;
            while j < bytes.len() && bytes[j].is_ascii_alphabetic() {
                j += 1;
            }
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'=' {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn svg_card(
    accent: &str,
    badge: &str,
    title: &str,
    subtitle: &str,
    rows: &[(&str, &str)],
    artwork: &str,
) -> String {
    let badge = xml_escape(badge);
    let title = xml_escape(title);
    let subtitle = xml_escape(subtitle);
    let mut row_svg = String::new();
    for (idx, (k, v)) in rows.iter().enumerate() {
        let y = 176 + idx * 34;
        row_svg.push_str(&format!(
            r##"<rect x="276" y="{y}" width="332" height="28" rx="7" fill="#f1f5f9"/>
<text x="290" y="{yt}" font-family="system-ui,sans-serif" font-size="13" font-weight="600" fill="#475569">{k}</text>
<text x="594" y="{yt}" text-anchor="end" font-family="system-ui,sans-serif" font-size="13" font-weight="700" fill="#0f172a">{v}</text>"##,
            y = y,
            yt = y + 18,
            k = xml_escape(k),
            v = xml_escape(v)
        ));
    }
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360" width="640" height="360">
  <defs>
    <linearGradient id="bgG" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#f8fafc"/>
      <stop offset="100%" stop-color="#eef2ff"/>
    </linearGradient>
    <linearGradient id="acG" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{accent}"/>
      <stop offset="100%" stop-color="#4f46e5"/>
    </linearGradient>
  </defs>
  <rect width="640" height="360" rx="22" fill="url(#bgG)"/>
  <rect x="16" y="16" width="608" height="328" rx="18" fill="#ffffff" stroke="#e2e8f0" stroke-width="1.5"/>
  <rect x="34" y="34" width="218" height="292" rx="14" fill="url(#bgG)" stroke="#e2e8f0"/>
  {artwork}
  <rect x="276" y="36" width="142" height="26" rx="13" fill="url(#acG)"/>
  <text x="347" y="53" text-anchor="middle" font-family="system-ui,sans-serif" font-size="11.5" font-weight="700" fill="#ffffff">{badge}</text>
  <text x="276" y="96" font-family="system-ui,sans-serif" font-size="22" font-weight="800" fill="#0f172a">{title}</text>
  <text x="276" y="126" font-family="system-ui,sans-serif" font-size="13.5" fill="#475569">{subtitle}</text>
  <line x1="276" y1="150" x2="608" y2="150" stroke="#e2e8f0"/>
  {row_svg}
  <text x="276" y="318" font-family="system-ui,sans-serif" font-size="11.5" font-weight="600" fill="{accent}">Hình ảnh tư vấn chính thức</text>
</svg>"##
    )
}

pub fn render_preset_visual_svg(slug: &str) -> Option<String> {
    let clean = slug.trim().trim_end_matches(".svg");
    match clean {
        "polo-01" => Some(svg_card(
            "#2563eb",
            "POLO-01 · BÁN CHẠY",
            "Áo Polo Cotton Pique",
            "Thoáng mát · Đen, Trắng, Navy",
            &[
                ("Giá niêm yết", "289.000đ"),
                ("Size có sẵn", "M · L · XL · 2XL"),
                ("Đổi trả", "Miễn phí 7 ngày"),
            ],
            r##"<path d="M98 112 L124 94 Q143 108 162 94 L188 112 L212 142 L190 156 L178 144 L178 248 L108 248 L108 144 L96 156 L74 142 Z" fill="#1d4ed8" stroke="#1e3a8a" stroke-width="2.5"/><path d="M124 94 L143 122 L162 94" fill="none" stroke="#ffffff" stroke-width="3"/><circle cx="143" cy="130" r="3" fill="#ffffff"/><circle cx="143" cy="144" r="3" fill="#ffffff"/><text x="143" y="294" text-anchor="middle" font-family="monospace" font-size="12" fill="#1e40af">COTTON PIQUE 100%</text>"##,
        )),
        "jean-02" => Some(svg_card(
            "#0284c7",
            "JEAN-02 · FORM ĐẸP",
            "Quần Jean Slimfit",
            "Co giãn 4 chiều · Không ra màu",
            &[
                ("Giá niêm yết", "450.000đ"),
                ("Size có sẵn", "29 · 30 · 31 · 32 · 34"),
                ("Bảo hành", "Đường chỉ 6 tháng"),
            ],
            r##"<path d="M104 92 L182 92 L192 256 L156 256 L143 158 L130 256 L94 256 Z" fill="#0369a1" stroke="#0c4a6e" stroke-width="2.5"/><line x1="102" y1="112" x2="184" y2="112" stroke="#bae6fd" stroke-width="2"/><text x="143" y="294" text-anchor="middle" font-family="monospace" font-size="12" fill="#0369a1">SLIMFIT DENIM</text>"##,
        )),
        "vay-03" => Some(svg_card(
            "#7c3aed",
            "VAY-03 · MẪU MỚI",
            "Váy Midi Linen Cổ Vuông",
            "Linen tưng mềm nhẹ thoáng mát",
            &[
                ("Giá niêm yết", "520.000đ"),
                ("Size có sẵn", "S · M · L"),
                ("Ưu đãi", "Freeship toàn quốc"),
            ],
            r##"<path d="M116 96 L170 96 L166 144 L204 254 L82 254 L120 144 Z" fill="#8b5cf6" stroke="#5b21b6" stroke-width="2.5"/><rect x="124" y="96" width="38" height="20" fill="#f8fafc"/><text x="143" y="294" text-anchor="middle" font-family="monospace" font-size="12" fill="#6d28d9">LINEN SUMMER EDITION</text>"##,
        )),
        "size-chart" => Some(svg_card(
            "#059669",
            "BẢNG CHỌN SIZE",
            "Bảng Size Áo & Quần Chuẩn",
            "Chọn đúng số đo ngay lần đầu",
            &[
                ("Size M / 29-30", "1m60-1m68 · 50-60kg"),
                ("Size L / 31-32", "1m68-1m75 · 61-70kg"),
                ("Size XL-2XL / 33-34", "1m74-1m85 · 71-92kg"),
            ],
            r##"<rect x="58" y="88" width="170" height="170" rx="14" fill="#ecfdf5" stroke="#10b981" stroke-width="2"/><text x="143" y="138" text-anchor="middle" font-family="system-ui,sans-serif" font-size="34" font-weight="800" fill="#059669">M · L · XL</text><text x="143" y="176" text-anchor="middle" font-family="system-ui,sans-serif" font-size="14" font-weight="700" fill="#065f46">Đo chiều cao &amp; cân nặng</text><text x="143" y="206" text-anchor="middle" font-family="system-ui,sans-serif" font-size="12" fill="#047857">Nhắn số đo để AI chọn chuẩn</text>"##,
        )),
        "cf-muoi" => Some(svg_card(
            "#d97706",
            "CF-MUOI · SIGNATURE",
            "Cà Phê Muối Kem Béo",
            "Cà phê rang mộc · Kem muối mịn",
            &[
                ("Ly lớn", "39.000đ"),
                ("Tùy chọn", "Ít đường · Đá riêng"),
                ("Giao hàng", "Freeship đơn 150k"),
            ],
            r##"<path d="M96 122 L190 122 L176 244 L110 244 Z" fill="#92400e"/><rect x="96" y="114" width="94" height="24" rx="10" fill="#fef3c7" stroke="#d97706" stroke-width="2"/><rect x="139" y="74" width="8" height="44" rx="4" fill="#f59e0b"/><text x="143" y="294" text-anchor="middle" font-family="monospace" font-size="12" fill="#b45309">SALTED CREAM COFFEE</text>"##,
        )),
        "ts-olong" => Some(svg_card(
            "#0d9488",
            "TS-OLONG · BEST SELLER",
            "Trà Sữa Ô Long Nướng",
            "Hương trà đậm · Trân châu trắng",
            &[
                ("Ly tiêu chuẩn", "45.000đ"),
                ("Topping thêm", "Trân châu 8k · Pudding 10k"),
                ("Đơn nhóm 10 ly", "Tặng 1 ly cùng loại"),
            ],
            r##"<path d="M98 118 L188 118 L175 244 L111 244 Z" fill="#d97706" fill-opacity="0.78" stroke="#0f766e" stroke-width="2.5"/><circle cx="126" cy="224" r="7" fill="#ffffff"/><circle cx="144" cy="228" r="7" fill="#ffffff"/><circle cx="160" cy="222" r="7" fill="#ffffff"/><rect x="140" y="72" width="7" height="50" fill="#0f766e"/><text x="143" y="294" text-anchor="middle" font-family="monospace" font-size="12" fill="#0f766e">ROASTED OOLONG TEA</text>"##,
        )),
        "cafe-menu" => Some(svg_card(
            "#b45309",
            "MENU QUÁN & FREESHIP",
            "Menu Cà Phê & Trà Mây",
            "Giao nóng/đá riêng trong 20 phút",
            &[
                ("Cà Phê Muối", "39.000đ / Ly Lớn"),
                ("Ô Long Nướng", "45.000đ / Trân châu trắng"),
                ("Ưu đãi VP", "Mua 10 tặng 1 · Freeship 3km"),
            ],
            r##"<rect x="64" y="84" width="158" height="196" rx="12" fill="#fffbeb" stroke="#f59e0b" stroke-width="2"/><text x="143" y="136" text-anchor="middle" font-family="system-ui,sans-serif" font-size="22" font-weight="800" fill="#92400e">MENU HÔM NAY</text><text x="143" y="172" text-anchor="middle" font-family="system-ui,sans-serif" font-size="13" fill="#b45309">Đặt nhanh qua Chat/Zalo</text><text x="143" y="210" text-anchor="middle" font-family="system-ui,sans-serif" font-size="13" font-weight="700" fill="#059669">Hotline: 0908 555 234</text>"##,
        )),
        "spa-skin-01" => Some(svg_card(
            "#db2777",
            "SPA-SKIN-01 · 60 PHÚT",
            "Chăm Sóc Da Chuyên Sâu",
            "Điện di tinh chất · Mặt nạ phục hồi",
            &[
                ("Giá liệu trình", "350.000đ / buổi"),
                ("Combo VIP", "Mua 5 tặng 1 buổi"),
                ("Đặt lịch", "Dời miễn phí trước 4h"),
            ],
            r##"<circle cx="143" cy="170" r="66" fill="#fdf2f8" stroke="#ec4899" stroke-width="2.5"/><path d="M143 122 C164 148 164 192 143 218 C122 192 122 148 143 122 Z" fill="#f472b6"/><text x="143" y="294" text-anchor="middle" font-family="monospace" font-size="12" fill="#be185d">SKIN THERAPY 60M</text>"##,
        )),
        "spa-mass-02" => Some(svg_card(
            "#059669",
            "SPA-MASS-02 · 45 PHÚT",
            "Massage Cổ Vai Gáy Thảo Dược",
            "Tinh dầu gừng quế ấm giảm mỏi",
            &[
                ("Giá dịch vụ", "250.000đ / buổi"),
                ("Thời gian", "45 phút thư giãn sâu"),
                ("Giờ mở cửa", "09:00 - 21:00 mỗi ngày"),
            ],
            r##"<circle cx="143" cy="170" r="66" fill="#ecfdf5" stroke="#10b981" stroke-width="2.5"/><ellipse cx="143" cy="190" rx="42" ry="18" fill="#34d399"/><ellipse cx="143" cy="166" rx="30" ry="14" fill="#10b981"/><ellipse cx="143" cy="146" rx="18" ry="10" fill="#059669"/><text x="143" y="294" text-anchor="middle" font-family="monospace" font-size="12" fill="#047857">HERBAL RELAXATION</text>"##,
        )),
        "spa-guide" => Some(svg_card(
            "#be185d",
            "HƯỚNG DẪN ĐẶT LỊCH",
            "An Nhiên Spa & Clinic",
            "Giữ chỗ trước chỉ với SĐT",
            &[
                ("Giờ phục vụ", "09:00 - 21:00 cả T7 & CN"),
                ("Dời lịch", "Miễn phí trước 4 tiếng"),
                ("Gói Combo", "Mua 5 buổi tặng 1"),
            ],
            r##"<rect x="64" y="88" width="158" height="184" rx="14" fill="#fdf2f8" stroke="#ec4899" stroke-width="2"/><text x="143" y="156" text-anchor="middle" font-family="system-ui,sans-serif" font-size="24" font-weight="800" fill="#be185d">BOOKING</text><text x="143" y="192" text-anchor="middle" font-family="system-ui,sans-serif" font-size="13" fill="#9d174d">Chọn liệu trình &amp; để SĐT</text>"##,
        )),
        "ent-seat-100" | "sme-starter" | "b2b-arch" => Some(svg_card(
            "#2563eb",
            "ENTERPRISE B2B",
            if clean == "ent-seat-100" {
                "Gói Enterprise 100 Nhân Sự"
            } else if clean == "sme-starter" {
                "Gói Khởi Động Chatbot SME"
            } else {
                "Kiến Trúc AgentMesh B2B"
            },
            "A2A + MCP 26 Tools + HITL + PII",
            &[
                ("Gói SME", "12.500.000đ · 26 MCP Tools"),
                ("Gói Enterprise", "115.000.000đ · SLA 99.95%"),
                ("Hạ tầng Rust", "~2 MB RAM · Audit SHA-256"),
            ],
            r##"<rect x="58" y="88" width="170" height="52" rx="10" fill="#dbeafe" stroke="#2563eb"/><text x="143" y="119" text-anchor="middle" font-family="monospace" font-size="12" font-weight="700" fill="#1e40af">Zalo · FB · TG · Web</text><rect x="58" y="156" width="170" height="52" rx="10" fill="#e0e7ff" stroke="#4f46e5"/><text x="143" y="187" text-anchor="middle" font-family="monospace" font-size="12" font-weight="700" fill="#3730a3">AgentMesh Core + HITL</text><rect x="58" y="224" width="170" height="52" rx="10" fill="#d1fae5" stroke="#059669"/><text x="143" y="255" text-anchor="middle" font-family="monospace" font-size="12" font-weight="700" fill="#065f46">CRM · ERP · CSV · RAG</text>"##,
        )),
        _ => None,
    }
}

fn hash_password_salted(salt_hex: &str, password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"agentmesh-admin-pw-v1:");
    hasher.update(salt_hex.as_bytes());
    hasher.update(b":");
    hasher.update(password.as_bytes());
    let mut digest = hasher.finalize();
    for _ in 0..4096 {
        let mut h = Sha256::new();
        h.update(digest);
        h.update(salt_hex.as_bytes());
        digest = h.finalize();
    }
    hex::encode(digest)
}

fn sign_hmac_hex(secret_hex: &str, payload: &str) -> String {
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret_hex.as_bytes()) else {
        return String::new();
    };
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
