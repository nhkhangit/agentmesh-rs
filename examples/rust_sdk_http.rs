//! Connect to a running AgentMesh-RS daemon over HTTP/JSON-RPC using AgentMeshClient.

use agentmesh_sdk::AgentMeshClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = AgentMeshClient::connect("http://127.0.0.1:8090");
    let health = client.health().await?;
    println!("Health: {health}");

    let task = client
        .dispatch_a2a("Inspect order ORD-1001 SLA and Nova Retail upgrade", None)
        .await?;
    println!("A2A Result: {}", task["result"]["id"]);
    Ok(())
}
