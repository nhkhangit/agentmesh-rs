//! Feature #3: Layered Runtime Config Loader (Defaults -> File -> ENV) & Validation.

use std::fs;
use std::path::Path;

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshConfig {
    pub service_name: String,
    pub bind_host: String,
    pub port: u16,
    pub data_dir: Option<String>,
    pub default_tenant_id: String,
    pub mcp_protocol_version: String,
    pub a2a_protocol_version: String,
    pub max_delegation_hops: usize,
    pub demo_mode: bool,
    pub vault_passphrase: String,
    pub llm_primary_provider: String,
    pub allow_outbound_domains: Vec<String>,
}

impl Default for MeshConfig {
    fn default() -> Self {
        Self {
            service_name: "agentmesh-rs".into(),
            bind_host: "127.0.0.1".into(),
            port: 8090,
            data_dir: None,
            default_tenant_id: "acme-enterprise".into(),
            mcp_protocol_version: "2025-03-26".into(),
            a2a_protocol_version: "1.0".into(),
            max_delegation_hops: 5,
            demo_mode: false,
            vault_passphrase: "agentmesh-dev-ephemeral-vault-key".into(),
            llm_primary_provider: "local-deterministic".into(),
            allow_outbound_domains: vec!["127.0.0.1".into(), "localhost".into()],
        }
    }
}

impl MeshConfig {
    pub fn load_layered(config_file: Option<&Path>) -> MeshResult<Self> {
        let mut cfg = Self::default();
        if let Some(path) = config_file {
            if path.exists() {
                let raw = fs::read_to_string(path)
                    .map_err(|e| MeshError::Internal(format!("config read failed: {e}")))?;
                let file_cfg: MeshConfig = serde_json::from_str(&raw)
                    .map_err(|e| MeshError::Validation(format!("invalid JSON config: {e}")))?;
                cfg = file_cfg;
            }
        }
        cfg.apply_env_overrides();
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn apply_env_overrides(&mut self) {
        if let Ok(v) = std::env::var("AGENTMESH_HOST") {
            if !v.trim().is_empty() {
                self.bind_host = v;
            }
        }
        if let Ok(v) = std::env::var("AGENTMESH_PORT") {
            if let Ok(p) = v.parse::<u16>() {
                self.port = p;
            }
        }
        if let Ok(v) = std::env::var("AGENTMESH_DATA_DIR") {
            if !v.trim().is_empty() {
                self.data_dir = Some(v);
            }
        }
        if let Ok(v) = std::env::var("AGENTMESH_TENANT") {
            if !v.trim().is_empty() {
                self.default_tenant_id = v;
            }
        }
        if let Ok(v) = std::env::var("AGENTMESH_DEMO") {
            self.demo_mode = v == "1" || v.eq_ignore_ascii_case("true");
        }
    }

    pub fn validate(&self) -> MeshResult<()> {
        if self.port == 0 {
            return Err(MeshError::Validation("port must be >= 1".into()));
        }
        if self.max_delegation_hops == 0 || self.max_delegation_hops > 16 {
            return Err(MeshError::Validation(
                "max_delegation_hops must be between 1 and 16".into(),
            ));
        }
        if self.vault_passphrase.len() < 12 {
            return Err(MeshError::Validation(
                "vault_passphrase must be at least 12 characters".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct ConfigManager {
    inner: RwLock<MeshConfig>,
}

impl ConfigManager {
    pub fn new(config: MeshConfig) -> MeshResult<Self> {
        config.validate()?;
        Ok(Self {
            inner: RwLock::new(config),
        })
    }

    pub fn get(&self) -> MeshConfig {
        self.inner.read().clone()
    }

    pub fn reload(&self, next: MeshConfig) -> MeshResult<()> {
        next.validate()?;
        *self.inner.write() = next;
        Ok(())
    }
}
