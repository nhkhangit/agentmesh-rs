//! MCP Client Caller + EmbeddedAgentMesh (Zero-Hop In-Process Rust Library Mode).

use std::sync::Arc;

use agentmesh_core::adapters::sdk::EnterpriseAdapter;
use agentmesh_core::kernel::config::MeshConfig;
use agentmesh_core::mcp::policy::ChatbotProfile;
use agentmesh_core::runtime::AgentMeshRuntime;
use serde_json::{json, Value};

use crate::client::{AgentMeshClient, SdkResult};

impl AgentMeshClient {
    pub async fn list_mcp_tools(&self) -> SdkResult<Value> {
        self.post_json(
            "/mcp",
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        )
        .await
    }

    pub async fn call_mcp_tool(&self, tool_name: &str, arguments: Value) -> SdkResult<Value> {
        self.post_json(
            "/mcp",
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": { "name": tool_name, "arguments": arguments }
            }),
        )
        .await
    }
}

/// Connect directly to AgentMesh inside your Rust service with zero HTTP overhead.
#[derive(Debug, Clone)]
pub struct EmbeddedAgentMesh {
    pub runtime: Arc<AgentMeshRuntime>,
}

impl EmbeddedAgentMesh {
    pub fn boot(demo_mode: bool) -> SdkResult<Self> {
        let cfg = MeshConfig {
            demo_mode,
            ..MeshConfig::default()
        };
        let rt = AgentMeshRuntime::build(cfg)?;
        Ok(Self {
            runtime: Arc::new(rt),
        })
    }

    pub fn with_config(cfg: MeshConfig) -> SdkResult<Self> {
        let rt = AgentMeshRuntime::build(cfg)?;
        Ok(Self {
            runtime: Arc::new(rt),
        })
    }

    pub fn register_custom_adapter(&self, adapter: Arc<dyn EnterpriseAdapter>) {
        self.runtime.adapters.register(adapter);
    }

    pub fn ask_agents(&self, prompt: &str) -> SdkResult<Value> {
        let task =
            self.runtime
                .a2a
                .router
                .dispatch(&self.runtime.default_tenant, prompt, None, None)?;
        Ok(serde_json::to_value(task)?)
    }

    pub fn call_mcp_tool(&self, tool_name: &str, arguments: Value) -> Option<Value> {
        self.runtime.mcp.handle_single(
            &self.runtime.default_tenant,
            ChatbotProfile::CtoAdmin,
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": { "name": tool_name, "arguments": arguments }
            }),
        )
    }

    pub fn list_features(&self) -> Value {
        serde_json::to_value(self.runtime.registry.list()).unwrap_or(Value::Null)
    }
}
