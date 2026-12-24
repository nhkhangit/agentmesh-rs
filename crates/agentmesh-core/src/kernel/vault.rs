//! Feature #4: AES-256-GCM Secret Vault for Adapter Credentials at Rest.

use std::collections::HashMap;

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use parking_lot::RwLock;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SealedSecret {
    pub name: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    pub key_version: u32,
}

#[derive(Debug)]
pub struct SecretVault {
    key: [u8; 32],
    key_version: u32,
    secrets: RwLock<HashMap<String, SealedSecret>>,
}

impl SecretVault {
    pub fn from_passphrase(passphrase: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(b"agentmesh-vault-v1:");
        hasher.update(passphrase.as_bytes());
        let digest = hasher.finalize();
        let mut key = [0_u8; 32];
        key.copy_from_slice(&digest);
        Self {
            key,
            key_version: 1,
            secrets: RwLock::new(HashMap::new()),
        }
    }

    pub fn put(&self, name: &str, plaintext: &str) -> MeshResult<SealedSecret> {
        if name.trim().is_empty() {
            return Err(MeshError::Validation("secret name cannot be empty".into()));
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| MeshError::Internal(format!("cipher init error: {e}")))?;
        let mut nonce_bytes = [0_u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|e| MeshError::Internal(format!("vault encrypt error: {e}")))?;
        let sealed = SealedSecret {
            name: name.to_string(),
            nonce_b64: B64.encode(nonce_bytes),
            ciphertext_b64: B64.encode(ciphertext),
            key_version: self.key_version,
        };
        self.secrets
            .write()
            .insert(name.to_string(), sealed.clone());
        Ok(sealed)
    }

    pub fn get(&self, name: &str) -> MeshResult<String> {
        let sealed = self
            .secrets
            .read()
            .get(name)
            .cloned()
            .ok_or_else(|| MeshError::NotFound(format!("secret '{name}' not found")))?;
        let nonce_bytes = B64
            .decode(&sealed.nonce_b64)
            .map_err(|e| MeshError::Internal(format!("invalid nonce encoding: {e}")))?;
        let ciphertext = B64
            .decode(&sealed.ciphertext_b64)
            .map_err(|e| MeshError::Internal(format!("invalid ciphertext encoding: {e}")))?;
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| MeshError::Internal(format!("cipher init error: {e}")))?;
        let plain = cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext.as_ref())
            .map_err(|_| MeshError::Forbidden("vault decryption authentication failed".into()))?;
        String::from_utf8(plain)
            .map_err(|e| MeshError::Internal(format!("secret utf8 decode error: {e}")))
    }

    pub fn masked_inventory(&self) -> Vec<String> {
        let mut names: Vec<String> = self.secrets.read().keys().cloned().collect();
        names.sort();
        names
    }

    /// Encrypt an arbitrary string inline for disk JSON persistence (`am-vault:v1:<nonce>:<ct>`).
    pub fn seal_string(&self, plaintext: &str) -> String {
        let trimmed = plaintext.trim();
        if trimmed.is_empty() || trimmed.starts_with("am-vault:v1:") {
            return trimmed.to_string();
        }
        let Ok(cipher) = Aes256Gcm::new_from_slice(&self.key) else {
            return trimmed.to_string();
        };
        let mut nonce_bytes = [0_u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        match cipher.encrypt(nonce, trimmed.as_bytes()) {
            Ok(ct) => format!("am-vault:v1:{}:{}", B64.encode(nonce_bytes), B64.encode(ct)),
            Err(_) => trimmed.to_string(),
        }
    }

    /// Decrypt an inline vaulted string; returns legacy plaintext values untouched.
    pub fn open_string(&self, stored: &str) -> String {
        let Some(rest) = stored.strip_prefix("am-vault:v1:") else {
            return stored.to_string();
        };
        let Some((nonce_b64, ct_b64)) = rest.split_once(':') else {
            return String::new();
        };
        let (Ok(nonce_bytes), Ok(ct)) = (B64.decode(nonce_b64), B64.decode(ct_b64)) else {
            return String::new();
        };
        if nonce_bytes.len() != 12 {
            return String::new();
        }
        let Ok(cipher) = Aes256Gcm::new_from_slice(&self.key) else {
            return String::new();
        };
        cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ct.as_ref())
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .unwrap_or_default()
    }
}
