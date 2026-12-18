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

    // Verify v0.107.0 3-click wizard assets, widget.js, QR SVG, Sample CSV, Single-Item Quick Add & Guide Chatbot
    assert!(landing_html.contains("./widget.js"));
    assert!(docs_html.contains("./widget.js"));
    assert!(html.contains("./widget.js"));
    assert!(html.contains("tab-embed-web"));
    assert!(html.contains("tab-embed-social"));

    let widget_js = reqwest::get(format!("{base}/widget.js"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(widget_js.contains("attachShadow"));
    assert!(widget_js.contains("/api/v1/guide-chat"));

    let qr_resp = reqwest::get(format!("{base}/api/v1/workspace/qr.svg"))
        .await
        .unwrap();
    assert_eq!(
        qr_resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or(""),
        "image/svg+xml; charset=utf-8"
    );
    let qr_svg = qr_resp.text().await.unwrap();
    assert!(qr_svg.contains("<svg"));

    let sample_csv = reqwest::get(format!("{base}/api/v1/workspace/sample.csv"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(sample_csv.contains("AO-SO-MI"));

    let add_item_resp: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/catalog/item"))
        .json(&serde_json::json!({
            "name": "Cà Phê Sữa Đá Sài Gòn",
            "price_vnd": 35000
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(add_item_resp["item"]["name"], "Cà Phê Sữa Đá Sài Gòn");
    assert!(add_item_resp["item"]["sku"]
        .as_str()
        .unwrap()
        .starts_with("SP-"));

    let guide_resp: serde_json::Value = client
        .post(format!("{base}/api/v1/guide-chat"))
        .header("X-Forwarded-Proto", "https")
        .header("Host", "geometal.store")
        .header("X-Forwarded-Prefix", "/agentmesh")
        .json(&serde_json::json!({ "message": "Nhúng bot lên Website thế nào?" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(guide_resp["reply"]
        .as_str()
        .unwrap()
        .contains("https://geometal.store/agentmesh/widget.js"));

    // Verify v0.108.0 critique fixes: white-label /chat (no admin link), Dual-Mode /app, Orders & Inbox, Delete endpoints
    assert!(!chat_html.contains("Mở Bảng Quản lý"));
    assert!(chat_html.contains("/api/v1/workspace/orders"));
    assert!(chat_html.contains("/api/v1/workspace/profile"));
    assert!(html.contains(r#"data-app-mode="engineer""#));
    assert!(html.contains(r#"id="view-inbox""#));
    assert!(html.contains(r#"id="ws-shop-name""#));

    let prof_saved: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/profile"))
        .json(&serde_json::json!({
            "shop_name": "Shop Nắng QA",
            "tagline": "Test",
            "hotline": "0909000111",
            "greeting": "",
            "accent_color": "#0284c7"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(prof_saved["shop_name"], "Shop Nắng QA");

    let ord_created: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/orders"))
        .json(&serde_json::json!({
            "customer_name": "Chị Lan",
            "phone": "0909111222",
            "sku": "POLO-01",
            "quantity": 1,
            "note": "Size L"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let oid = ord_created["order"]["order_id"].as_str().unwrap();
    assert!(oid.starts_with("DH-"));

    let ord_upd: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/orders/{oid}/status"))
        .json(&serde_json::json!({ "status": "confirmed" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(ord_upd["order"]["status"], "da_goi");

    let logs_resp: serde_json::Value = reqwest::get(format!("{base}/api/v1/workspace/chat-logs"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(logs_resp["count"].as_u64().unwrap() >= 1);

    let del_item = client
        .delete(format!("{base}/api/v1/workspace/catalog/VAY-03"))
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(del_item, reqwest::StatusCode::OK);

    let del_kb = client
        .delete(format!("{base}/api/v1/workspace/kb/SHOP-SHIP-01"))
        .send()
        .await
        .unwrap()
        .status();
    assert_eq!(del_kb, reqwest::StatusCode::OK);

    // Verify v0.109.0 WordPress Plugin .zip download & Zalo OA Webhook + Config endpoints
    let zip_resp = reqwest::get(format!("{base}/downloads/agentmesh-wordpress-plugin.zip"))
        .await
        .unwrap();
    assert_eq!(zip_resp.status(), reqwest::StatusCode::OK);
    let zip_bytes = zip_resp.bytes().await.unwrap();
    assert_eq!(&zip_bytes[0..4], b"PK\x03\x04");
    assert!(String::from_utf8_lossy(&zip_bytes).contains("agentmesh-chat/agentmesh-chat.php"));

    let zalo_get = reqwest::get(format!("{base}/api/v1/webhooks/zalo"))
        .await
        .unwrap()
        .status();
    assert_eq!(zalo_get, reqwest::StatusCode::OK);

    let zalo_evt: serde_json::Value = client
        .post(format!("{base}/api/v1/webhooks/zalo"))
        .json(&serde_json::json!({
            "event_name": "user_send_text",
            "app_id": "test-app",
            "timestamp": "123456",
            "sender": { "id": "zalo-user-1" },
            "message": { "text": "Áo polo giá bao nhiêu?" }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(zalo_evt["ok"], true);
    assert!(zalo_evt["matched_products"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["sku"] == "POLO-01"));

    assert!(html.contains(r#"id="tab-embed-wp""#));
    assert!(html.contains(r#"id="ws-zalo-sim-btn""#));
    assert!(html.contains(r#"id="tab-embed-messenger""#));
    assert!(html.contains(r#"id="tab-embed-telegram""#));

    // Verify v0.110.0 Facebook Messenger Meta Handshake & POST event + Telegram Bot Webhook
    let fb_chal = reqwest::get(format!(
        "{base}/api/v1/webhooks/facebook?hub.mode=subscribe&hub.verify_token=agentmesh-fb-verify&hub.challenge=CHAL_999"
    ))
    .await
    .unwrap();
    assert_eq!(fb_chal.status(), reqwest::StatusCode::OK);
    assert_eq!(fb_chal.text().await.unwrap(), "CHAL_999");

    let fb_bad = reqwest::get(format!(
        "{base}/api/v1/webhooks/facebook?hub.mode=subscribe&hub.verify_token=wrong&hub.challenge=NO"
    ))
    .await
    .unwrap();
    assert_eq!(fb_bad.status(), reqwest::StatusCode::FORBIDDEN);

    let fb_evt: serde_json::Value = client
        .post(format!("{base}/api/v1/webhooks/facebook"))
        .json(&serde_json::json!({
            "object": "page",
            "entry": [{
                "messaging": [{
                    "sender": { "id": "fb-psid-1" },
                    "message": { "text": "Áo polo giá bao nhiêu?" }
                }]
            }]
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(fb_evt["ok"], true);
    assert!(fb_evt["matched_products"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["sku"] == "POLO-01"));

    let tg_evt: serde_json::Value = client
        .post(format!("{base}/api/v1/webhooks/telegram"))
        .json(&serde_json::json!({
            "update_id": 1001,
            "message": {
                "chat": { "id": 778899 },
                "text": "Áo polo giá bao nhiêu?"
            }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(tg_evt["ok"], true);
    assert!(tg_evt["matched_products"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["sku"] == "POLO-01"));

    // Verify Dedicated Subdomain URL generation (Host: agentmesh.geometal.store, no X-Forwarded-Prefix)
    let sub_mcp_cfg: serde_json::Value = client
        .get(format!("{base}/api/v1/mcp/configs"))
        .header("X-Forwarded-Proto", "https")
        .header("Host", "agentmesh.geometal.store")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        sub_mcp_cfg["http_cursor_windsurf_antigravity"]["mcpServers"]["agentmesh-rs-http"]["url"],
        "https://agentmesh.geometal.store/mcp"
    );

    let sub_tg: serde_json::Value = client
        .get(format!("{base}/api/v1/integrations/telegram"))
        .header("X-Forwarded-Proto", "https")
        .header("Host", "agentmesh.geometal.store")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        sub_tg["webhook_url"],
        "https://agentmesh.geometal.store/api/v1/webhooks/telegram"
    );

    let sub_fb: serde_json::Value = client
        .get(format!("{base}/api/v1/integrations/facebook"))
        .header("X-Forwarded-Proto", "https")
        .header("Host", "agentmesh.geometal.store")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        sub_fb["webhook_url"],
        "https://agentmesh.geometal.store/api/v1/webhooks/facebook"
    );

    let sub_guide: serde_json::Value = client
        .post(format!("{base}/api/v1/guide-chat"))
        .header("X-Forwarded-Proto", "https")
        .header("Host", "agentmesh.geometal.store")
        .json(&serde_json::json!({ "message": "Nhúng bot lên Website thế nào?" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(sub_guide["reply"]
        .as_str()
        .unwrap()
        .contains("https://agentmesh.geometal.store/widget.js"));

    // Verify v0.112.0 Rich-Media Upload, Preset SVGs, Chat Visual Attachments & Subdomain Webhook Images
    let preset_svg = reqwest::get(format!("{base}/api/v1/media/preset/polo-01.svg"))
        .await
        .unwrap();
    assert_eq!(preset_svg.status(), reqwest::StatusCode::OK);
    assert!(preset_svg.text().await.unwrap().contains("POLO-01"));

    let size_svg = reqwest::get(format!("{base}/api/v1/media/preset/size-chart.svg"))
        .await
        .unwrap();
    assert_eq!(size_svg.status(), reqwest::StatusCode::OK);
    assert!(size_svg.text().await.unwrap().contains("Size"));

    let up_resp: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/media/upload"))
        .json(&serde_json::json!({
            "filename": "polo-real.png",
            "content_type": "image/png",
            "data_base64": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let up_path = up_resp["path"].as_str().unwrap();
    assert!(up_path.starts_with("/uploads/img-"));
    let fetched_img = reqwest::get(format!("{base}{up_path}")).await.unwrap();
    assert_eq!(fetched_img.status(), reqwest::StatusCode::OK);
    assert_eq!(
        fetched_img
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or(""),
        "image/png"
    );

    let set_img: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/catalog/POLO-01/image"))
        .json(&serde_json::json!({ "image_url": up_path }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(set_img["item"]["image_url"], up_path);

    let visual_chat: serde_json::Value = client
        .post(format!("{base}/api/v1/chat"))
        .header("X-Forwarded-Proto", "https")
        .header("Host", "agentmesh.geometal.store")
        .json(&serde_json::json!({ "message": "Xem bảng chọn size áo polo và gửi ảnh giúp mình" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let atts = visual_chat["attachments"].as_array().unwrap();
    assert!(!atts.is_empty());
    assert!(atts.iter().any(|a| {
        a["url"]
            .as_str()
            .unwrap_or("")
            .starts_with(&format!("https://agentmesh.geometal.store{up_path}"))
    }));

    let tg_img_evt: serde_json::Value = client
        .post(format!("{base}/api/v1/webhooks/telegram"))
        .header("X-Forwarded-Proto", "https")
        .header("Host", "agentmesh.geometal.store")
        .json(&serde_json::json!({
            "update_id": 1120,
            "message": { "chat": { "id": 778899 }, "text": "Áo polo giá bao nhiêu?" }
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        tg_img_evt["telegram_delivery"]["attached_photo"].as_str(),
        Some(format!("https://agentmesh.geometal.store{up_path}").as_str())
    );

    server.abort();
}
