# Rust SDK & Integration Guide (`agentmesh-sdk`)

Connect to AgentMesh-RS from your Rust codebase either **in-process (zero network hop)** or **remotely over HTTP/JSON-RPC**.

## 1. Zero-Hop Embedded Library Mode
```rust
use agentmesh_sdk::EmbeddedAgentMesh;
use serde_json::json;

let mesh = EmbeddedAgentMesh::boot(true)?;
let res = mesh.ask_agents("Check order ORD-1001 SLA and Nova Retail upgrade")?;
let roi = mesh.call_mcp_tool("roi_get_summary", json!({}));
```

## 2. Remote HTTP Client Mode
```rust
use agentmesh_sdk::AgentMeshClient;

let client = AgentMeshClient::connect("http://127.0.0.1:8090");
let wf = client.start_workflow("sla-credit", Some(2)).await?;
let run_id = wf["run_id"].as_str().unwrap();
client.steer_workflow(run_id, "Approve 10% credit via Rust SDK", Some("HITL-101")).await?;
```
See working runnable examples in [`examples/`](../examples/).
