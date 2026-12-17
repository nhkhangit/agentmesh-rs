//! Feature SDK Core: AgentMeshClient, ClientConfig, Health & Catalog APIs.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SdkError {
    #[error("HTTP transport error: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Server returned status {status}: {body}")]
    Remote { status: u16, body: String },
    #[error("Core runtime error: {0}")]
    Core(#[from] agentmesh_core::MeshError),
}

pub type SdkResult<T> = Result<T, SdkError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    pub base_url: String,
    pub tenant_id: String,
    pub bearer_token: Option<String>,
    pub mcp_profile: String,
    pub timeout_secs: u64,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:8090".into(),
            tenant_id: "acme-enterprise".into(),
            bearer_token: None,
            mcp_profile: "cto-admin".into(),
            timeout_secs: 15,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AgentMeshClient {
    pub config: ClientConfig,
    pub(crate) http: reqwest::Client,
}

impl AgentMeshClient {
    pub fn connect(base_url: impl Into<String>) -> Self {
        Self::with_config(ClientConfig {
            base_url: base_url.into(),
            ..ClientConfig::default()
        })
    }

    pub fn with_config(config: ClientConfig) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs.max(1)))
            .build()
            .unwrap_or_default();
        Self { config, http }
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!(
            "{}/{}",
            self.config.base_url.trim_end_matches('/'),
            path.trim_start_matches('/')
        )
    }

    pub(crate) async fn get_json(&self, path: &str) -> SdkResult<Value> {
        let mut req = self
            .http
            .get(self.url(path))
            .header("X-Tenant-Id", &self.config.tenant_id)
            .header("X-MCP-Profile", &self.config.mcp_profile);
        if let Some(ref tok) = self.config.bearer_token {
            req = req.bearer_auth(tok);
        }
        let resp = req.send().await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            return Err(SdkError::Remote {
                status: status.as_u16(),
                body: text,
            });
        }
        Ok(serde_json::from_str(&text)?)
    }

    pub(crate) async fn post_json(&self, path: &str, body: &Value) -> SdkResult<Value> {
        let mut req = self
            .http
            .post(self.url(path))
            .header("X-Tenant-Id", &self.config.tenant_id)
            .header("X-MCP-Profile", &self.config.mcp_profile)
            .json(body);
        if let Some(ref tok) = self.config.bearer_token {
            req = req.bearer_auth(tok);
        }
        let resp = req.send().await?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            return Err(SdkError::Remote {
                status: status.as_u16(),
                body: text,
            });
        }
        Ok(serde_json::from_str(&text)?)
    }

    pub async fn health(&self) -> SdkResult<Value> {
        self.get_json("/health").await
    }

    pub async fn agent_card(&self) -> SdkResult<Value> {
        self.get_json("/.well-known/agent-card.json").await
    }

    pub async fn list_features(&self) -> SdkResult<Value> {
        self.get_json("/api/v1/features").await
    }

    pub async fn roi_summary(&self) -> SdkResult<Value> {
        self.get_json("/api/v1/roi/summary").await
    }
}
