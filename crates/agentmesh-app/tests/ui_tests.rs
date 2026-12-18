use std::sync::Arc;

use tokio::net::TcpListener;

use agentmesh_app::http::build_app_router;
use agentmesh_core::kernel::config::MeshConfig;
use agentmesh_core::runtime::AgentMeshRuntime;

#[tokio::test]
async fn test_embedded_control_plane_ui_and_accessibility() {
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

    let base = format!("http://{addr}");
    let landing_html = reqwest::get(format!("{base}/"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(landing_html.contains("<video"));
    assert!(landing_html.contains("agentmesh-intro.mp4"));
    assert!(landing_html.contains("./app"));
    assert!(landing_html.contains("./docs"));
    assert!(landing_html.contains(r#"id="lang-toggle-btn""#));

    let docs_html = reqwest::get(format!("{base}/docs"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(docs_html.contains(r#"id="docs-toc""#));
    assert!(docs_html.contains("step-1"));
    assert!(docs_html.contains("step-6"));
    assert!(docs_html.contains("install.ps1"));

    let html = reqwest::get(format!("{base}/app"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(html.contains(r#"<meta name="color-scheme" content="light dark""#));
    assert!(html.contains(r#"<dialog id="cmd-palette""#));
    assert!(html.contains(r#"<dialog id="install-local-dialog""#));
    assert!(html.contains(r#"id="mcp-profile-select""#));
    assert!(html.contains(r#"id="lang-toggle-btn""#));
    assert!(html.contains(r#"id="demo-result-panel""#));
    assert!(html.contains(r#"data-demo-scenario="support""#));
    assert!(html.contains(r#"id="voice-ws-btn""#));
    assert!(html.contains(r#"id="toast-region""#));
    assert!(!html.contains("MCP `2025-03-26`"));
    assert!(!html.contains("(`POST /mcp`)"));
    assert!(!html.contains("`WS /ws/voice/{session}`"));
    assert!(html.contains(r#"href="./assets/styles.css""#));
    assert!(html.contains(r#"popover="auto""#));
    assert!(html.contains("AgentMesh<span class=\"brand-rs\">-RS</span>"));

    let eval_custom: serde_json::Value = reqwest::Client::new()
        .post(format!("{base}/api/v1/evals/run"))
        .json(&serde_json::json!({
            "case_name": "custom-keywords-test",
            "output": "Meridian Logistics audit compliance verified on ACC-903.",
            "keywords": ["Meridian", "Logistics"]
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(eval_custom["passed"], true);
    assert_eq!(eval_custom["groundedness_score"], 1.0);

    let ps1 = reqwest::get(format!("{base}/install.ps1"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(ps1.contains("agentmesh-windows-x86_64.exe"));

    let sh = reqwest::get(format!("{base}/install.sh"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(sh.contains("agentmesh-linux-x86_64"));

    let forwarded_cfg: serde_json::Value = reqwest::Client::new()
        .get(format!("{base}/api/v1/mcp/configs"))
        .header("X-Forwarded-Proto", "https")
        .header("Host", "geometal.store")
        .header("X-Forwarded-Prefix", "/agentmesh")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        forwarded_cfg["http_cursor_windsurf_antigravity"]["mcpServers"]["agentmesh-rs-http"]["url"],
        "https://geometal.store/agentmesh/mcp"
    );

    let css = reqwest::get(format!("{base}/assets/styles.css"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(css.contains("light-dark("));
    assert!(css.contains("@container (width < 460px)"));

    let js = reqwest::get(format!("{base}/assets/app.js"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(js.contains("switchView"));
    assert!(css.contains("focus-visible"));
    assert!(html.contains("aria-live=\"polite\""));

    let openapi: serde_json::Value = reqwest::get(format!("{base}/openapi.json"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(openapi["openapi"], "3.1.0");

    let mcp_cfgs: serde_json::Value = reqwest::get(format!("{base}/api/v1/mcp/configs"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(mcp_cfgs["stdio_claude_desktop"]["mcpServers"]["agentmesh-rs"].is_object());

    // Verify standalone /chat page & grounded Vietnamese Workspace Chat + HITL + PII redaction
    let chat_html = reqwest::get(format!("{base}/chat"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(chat_html.contains("chat-feed"));
    assert!(chat_html.contains("/api/v1/chat"));

    let client = reqwest::Client::new();
    let chat_resp: serde_json::Value = client
        .post(format!("{base}/api/v1/chat"))
        .json(&serde_json::json!({
            "message": "Áo polo giá bao nhiêu, đổi trả ra sao, giảm giá 20% được không? SĐT 0909123456"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(chat_resp["matched_products"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["sku"] == "POLO-01"));
    assert!(chat_resp["pii_redacted"].as_u64().unwrap() >= 1);
    assert!(chat_resp["hitl_created"].is_string());

    // Verify Custom REST-to-MCP SSRF rejection + dynamic registration in MCP tools/list
    let ssrf_status = client
        .post(format!("{base}/api/v1/custom-tools"))
        .json(&serde_json::json!({
            "name": "bad_local",
            "description": "Should block localhost",
            "method": "GET",
            "url_template": "http://127.0.0.1:8090/health",
            "required_scope": "read:*",
            "requires_approval": false
        }))
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(ssrf_status, reqwest::StatusCode::BAD_REQUEST);

    let reg_resp: serde_json::Value = client
        .post(format!("{base}/api/v1/custom-tools"))
        .json(&serde_json::json!({
            "name": "public_order_api",
            "description": "Lookup external REST order",
            "method": "GET",
            "url_template": "https://httpbin.org/get?id={{id}}",
            "required_scope": "read:*",
            "requires_approval": false
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(reg_resp["total_mcp_tools"], 27);

    let mcp_list: serde_json::Value = client
        .post(format!("{base}/mcp"))
        .json(&serde_json::json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/list" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(mcp_list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "public_order_api"));

    server.abort();
}
