//! Demonstrate chatbot intervention via MCP tools (start workflow -> steer -> resume).

use agentmesh_sdk::EmbeddedAgentMesh;
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mesh = EmbeddedAgentMesh::boot(true)?;
    let started = mesh
        .call_mcp_tool(
            "workflow_start",
            json!({ "name": "chatbot-intervention-demo", "pause_at_step": 1 }),
        )
        .unwrap();
    let run_id = started["result"]["structuredContent"]["run_id"]
        .as_str()
        .unwrap()
        .to_string();
    let resumed = mesh
        .call_mcp_tool(
            "workflow_steer_resume",
            json!({
                "run_id": run_id,
                "instruction": "Chatbot verified customer tier: approve 10% credit",
                "hitl_id": "HITL-101"
            }),
        )
        .unwrap();
    println!(
        "Steered status: {}",
        resumed["result"]["structuredContent"]["workflow"]["status"]
    );
    Ok(())
}
