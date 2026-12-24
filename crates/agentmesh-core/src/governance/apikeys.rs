//! Feature #18: Scoped Bearer / API Key Lifecycle Manager (SHA-256 hashed at rest).

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use chrono::Utc;
use parking_lot::RwLock;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::governance::rbac::Role;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyRecord {
    pub id: String,
    pub prefix: String,
    pub tenant_id: String,
    pub role: Role,
    pub key_hash: String,
    pub created_at: String,
    pub revoked: bool,
}

#[derive(Debug, Default)]
pub struct ApiKeyManager {
    data_path: Option<PathBuf>,
    keys: RwLock<HashMap<String, ApiKeyRecord>>,
}

impl ApiKeyManager {
    pub fn new() -> Self {
        Self {
            data_path: None,
            keys: RwLock::new(HashMap::new()),
        }
    }

    pub fn open(data_dir: Option<&str>) -> Self {
        let path = data_dir.map(|d| PathBuf::from(d).join("api_keys.json"));
        let mut map = HashMap::new();
        if let Some(ref p) = path {
            if let Ok(raw) = fs::read_to_string(p) {
                if let Ok(list) = serde_json::from_str::<Vec<ApiKeyRecord>>(&raw) {
                    for rec in list {
                        map.insert(rec.key_hash.clone(), rec);
                    }
                }
            }
        }
        Self {
            data_path: path,
            keys: RwLock::new(map),
        }
    }

    fn persist(&self, map: &HashMap<String, ApiKeyRecord>) {
        if let Some(ref p) = self.data_path {
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let list: Vec<&ApiKeyRecord> = map.values().collect();
            if let Ok(bytes) = serde_json::to_vec_pretty(&list) {
                let _ = fs::write(p, bytes);
            }
        }
    }

    pub fn issue(&self, id: &str, tenant_id: &str, role: Role) -> (String, ApiKeyRecord) {
        let mut raw = [0_u8; 24];
        rand::thread_rng().fill_bytes(&mut raw);
        let token = format!("am_live_{}", hex::encode(raw));
        let prefix = token.chars().take(16).collect::<String>();
        let rec = ApiKeyRecord {
            id: id.to_string(),
            prefix,
            tenant_id: tenant_id.to_string(),
            role,
            key_hash: hash_token(&token),
            created_at: Utc::now().to_rfc3339(),
            revoked: false,
        };
        let mut guard = self.keys.write();
        guard.insert(rec.key_hash.clone(), rec.clone());
        self.persist(&guard);
        (token, rec)
    }

    pub fn verify(&self, token: &str) -> MeshResult<ApiKeyRecord> {
        let hashed = hash_token(token.trim());
        let rec = self
            .keys
            .read()
            .get(&hashed)
            .cloned()
            .ok_or_else(|| MeshError::Unauthorized("invalid API key".into()))?;
        if rec.revoked {
            return Err(MeshError::Unauthorized("API key has been revoked".into()));
        }
        Ok(rec)
    }

    pub fn revoke(&self, id: &str) -> MeshResult<()> {
        let mut guard = self.keys.write();
        let rec = guard
            .values_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| MeshError::NotFound(format!("API key '{id}' not found")))?;
        rec.revoked = true;
        self.persist(&guard);
        Ok(())
    }

    pub fn delete(&self, id: &str) -> MeshResult<()> {
        let mut guard = self.keys.write();
        let before = guard.len();
        guard.retain(|_, r| r.id != id);
        if guard.len() == before {
            return Err(MeshError::NotFound(format!("API key '{id}' not found")));
        }
        self.persist(&guard);
        Ok(())
    }

    pub fn list_redacted(&self) -> Vec<ApiKeyRecord> {
        let mut out: Vec<ApiKeyRecord> = self
            .keys
            .read()
            .values()
            .map(|r| ApiKeyRecord {
                key_hash: "<sha256-sealed>".into(),
                ..r.clone()
            })
            .collect();
        out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        out
    }
}

fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}
