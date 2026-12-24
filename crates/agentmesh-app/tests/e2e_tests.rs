use std::sync::Arc;

use serde_json::json;
use tokio::net::TcpListener;

use agentmesh_app::http::build_app_router;
use agentmesh_core::kernel::config::MeshConfig;
use agentmesh_core::runtime::AgentMeshRuntime;
use agentmesh_sdk::{AgentMeshClient, EmbeddedAgentMesh};

#[tokio::test]
async fn test_live_http_sdk_mcp_workflow_hitl_voice_and_metrics() {
    let cfg = MeshConfig {
        demo_mode: true,
        ..MeshConfig::default()
    };
    let rt = Arc::new(AgentMeshRuntime::build(cfg).unwrap());
    let app = build_app_router(rt);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let base_url = format!("http://{addr}");
    let client = AgentMeshClient::connect(&base_url);

    // 1. Health & A2A Card & 50 Features
    let health = client.health().await.unwrap();
    assert_eq!(health["status"], "ok");
    assert_eq!(health["features_enabled"], 50);
    // The demo runtime includes 26 core tools and a live shop workspace.
    assert_eq!(health["mcp_tools"], 29);

    let card = client.agent_card().await.unwrap();
    assert_eq!(card["skills"].as_array().unwrap().len(), 5);

    // 2. A2A dispatch over HTTP
    let task_resp = client
        .dispatch_a2a(
            "Check order ORD-1001 SLA and Nova Retail upgrade",
            Some("sdk-msg-1"),
        )
        .await
        .unwrap();
    assert_eq!(task_resp["result"]["state"], "TASK_STATE_COMPLETED");

    // 3. MCP Tools List & Intervention
    let tools = client.list_mcp_tools().await.unwrap();
    let registered = tools["result"]["tools"].as_array().unwrap();
    assert_eq!(health["mcp_tools"], registered.len());
    for name in ["shop_list_catalog", "shop_search_kb", "shop_list_orders"] {
        assert!(registered.iter().any(|tool| tool["name"] == name));
    }
    let mcp_call = client
        .call_mcp_tool("erp_lookup_order", json!({ "order_id": "ORD-1001" }))
        .await
        .unwrap();
    assert_eq!(mcp_call["result"]["isError"], false);

    // 4. Workflow Start + Operator Steer + HITL Decision
    let wf = client
        .start_workflow("e2e-playbook", Some(2))
        .await
        .unwrap();
    let run_id = wf["run_id"].as_str().unwrap();
    let steered = client
        .steer_workflow(run_id, "SDK verified customer SLA credit", Some("HITL-101"))
        .await
        .unwrap();
    assert_eq!(steered["workflow"]["status"], "completed");

    let hitl = client
        .decide_hitl("HITL-102", "approved", Some("Approved via SDK E2E"))
        .await
        .unwrap();
    assert_eq!(hitl["state"], "approved");

    // 5. Voice AI Turn & Barge-In over HTTP
    let v = client
        .voice_turn("sdk-voice-1", "Check order ORD-1001", Some(1))
        .await
        .unwrap();
    assert_eq!(v["metrics"]["interrupted"], true);
    assert_eq!(v["metrics"]["audioChunksEmitted"], 1);

    // 6. Prometheus /metrics & Embedded Mode
    let metrics_text = reqwest::get(format!("{base_url}/metrics"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(metrics_text.contains("agentmesh_features_enabled 50"));

    let embedded = EmbeddedAgentMesh::boot(true).unwrap();
    let emb_res = embedded.ask_agents("Check Nova Retail ARR tier").unwrap();
    assert_eq!(emb_res["state"], "TASK_STATE_COMPLETED");

    server.abort();
}
