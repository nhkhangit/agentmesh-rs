//! Feature #18: Scoped Bearer / API Key Lifecycle Manager (SHA-256 hashed at rest).

use std::collections::HashMap;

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
    keys: RwLock<HashMap<String, ApiKeyRecord>>,
}

impl ApiKeyManager {
    pub fn new() -> Self {
        Self {
            keys: RwLock::new(HashMap::new()),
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
        self.keys.write().insert(rec.key_hash.clone(), rec.clone());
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
        Ok(())
    }

    pub fn list_redacted(&self) -> Vec<ApiKeyRecord> {
        self.keys
            .read()
            .values()
            .map(|r| ApiKeyRecord {
                key_hash: "<sha256-sealed>".into(),
                ..r.clone()
            })
            .collect()
    }
}

fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}
