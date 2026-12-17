//! Connect to AgentMesh-RS directly in Rust code with zero network overhead.

use agentmesh_sdk::EmbeddedAgentMesh;
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mesh = EmbeddedAgentMesh::boot(true)?;
    let task = mesh.ask_agents("Check order ORD-1001 SLA and Nova Retail upgrade")?;
    println!("A2A task state: {}", task["state"]);

    let mcp = mesh.call_mcp_tool("roi_get_summary", json!({}));
    println!("MCP ROI tool output: {:?}", mcp);
    Ok(())
}
