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
    let initial_tools = rt.mcp.list_tools().len();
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

    let shop = reqwest::get(format!("{base}/app"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    for id in [
        "view-catalog",
        "view-channels",
        "view-orders",
        "view-approvals",
        "view-settings",
        "product-dialog",
        "policy-dialog",
        "csv-file-input",
        "toast-region",
    ] {
        assert!(
            shop.contains(&format!(r#"id="{id}""#)),
            "missing shop control {id}"
        );
    }
    assert!(shop.contains(r#"src="./assets/shop.js""#));
    assert!(shop.contains(r#"href="./dev""#));
    assert!(shop.contains(r#"href="./start""#));
    assert!(shop.contains(r#"aria-live="polite""#));

    let developer = reqwest::get(format!("{base}/dev"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    for id in [
        "dev-studio",
        "dev-playground",
        "dev-security",
        "mcp-config-dialog",
    ] {
        assert!(
            developer.contains(&format!(r#"id="{id}""#)),
            "missing developer control {id}"
        );
    }
    assert!(developer.contains(r#"src="./assets/dev.js""#));
    for script in ["shop", "dev", "ui"] {
        let asset = reqwest::get(format!("{base}/assets/{script}.js"))
            .await
            .unwrap();
        assert_eq!(asset.status(), 200);
        assert!(asset.headers()["Content-Type"]
            .to_str()
            .unwrap()
            .starts_with("application/javascript"));
        let content = asset.text().await.unwrap();
        let marker = if script == "ui" {
            "MeshUI"
        } else {
            "switchView"
        };
        assert!(content.contains(marker));
    }

    let html = reqwest::get(format!("{base}/console"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    for view in [
        "workspace",
        "inbox",
        "workflows",
        "overview",
        "mcp",
        "a2a",
        "voice",
        "adapters",
        "traces",
        "governance",
        "orders",
        "catalog",
        "channels",
        "approvals",
        "settings",
    ] {
        let linked = reqwest::get(format!("{base}/app?lang=en&view={view}"))
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        let expected = if shop.contains(&format!(r#"id="view-{view}""#)) {
            &shop
        } else {
            &html
        };
        assert!(linked == *expected, "wrong interface for {view}");
    }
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

    // Simulated channels stay local. Duplicate clicks must never run an action twice.
    let simulated: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/simulate/zalo"))
        .json(&serde_json::json!({"message": "Giảm giá 15% được không?"}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let request_id = simulated["hitl_created"].as_str().unwrap();
    let endpoint = format!("{base}/api/v1/hitl/{request_id}/decide");
    for invalid in [
        serde_json::json!({}),
        serde_json::json!({"decision":"unknown"}),
    ] {
        let response = client.post(&endpoint).json(&invalid).send().await.unwrap();
        assert_eq!(response.status(), 400);
    }
    let approve = || {
        client
            .post(&endpoint)
            .json(&serde_json::json!({"decision":"approved"}))
            .send()
    };
    let (a, b) = tokio::join!(approve(), approve());
    let mut responses = [a.unwrap(), b.unwrap()];
    responses.sort_by_key(|r| r.status().as_u16());
    let [accepted, duplicate] = responses;
    assert_eq!(duplicate.status(), 409);
    assert_eq!(accepted.status(), 200);
    let decision: serde_json::Value = accepted.json().await.unwrap();
    assert_eq!(decision["state"], "approved");
    assert_eq!(decision["action_result"], "Đã duyệt trong chế độ chạy thử");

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
    assert_eq!(reg_resp["total_mcp_tools"], initial_tools + 1);

    let mcp_list: serde_json::Value = client
        .post(format!("{base}/mcp"))
        .json(&serde_json::json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/list" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        mcp_list["result"]["tools"].as_array().unwrap().len(),
        initial_tools + 1
    );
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
    let imported: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/catalog/import-csv"))
        .json(&serde_json::json!({ "csv": sample_csv }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(imported["imported"], 3);
    assert!(imported["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|item| item["name"] != "name"));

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

    // Verify QA UX audit upgrades: Workspace Lightbox, dynamic simulator inputs, full EN i18n, chat quantity & hotline link, guide tab labels
    assert!(html.contains(r#"id="ws-img-lightbox""#));
    assert!(html.contains(r#"id="ws-zalo-sim-input""#));
    assert!(html.contains(r#"id="ws-fb-sim-input""#));
    assert!(html.contains(r#"id="ws-tg-sim-input""#));
    assert!(html.contains(r#"id="ws-kb-count""#));

    let landing_html = reqwest::get(format!("{base}/"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(landing_html.contains(r#"<h1 data-i18n="hero_title">Trợ lý bán hàng"#));
    assert!(landing_html.contains("One sales assistant across your shop channels"));
    assert!(landing_html.contains(r#"name="description""#));
    for link in ["./console", "./app", "./chat", "./dev", "./start#step-3"] {
        assert!(landing_html.contains(&format!(r#"href="{link}""#)));
    }
    let quick_start = reqwest::get(format!("{base}/start"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    for id in [
        "docs-tab-shop",
        "docs-tab-dev",
        "docs-pane-shop",
        "docs-pane-dev",
        "step-3",
    ] {
        assert!(quick_start.contains(&format!(r#"id="{id}""#)));
    }

    let docs_html = reqwest::get(format!("{base}/docs"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(docs_html.contains(
        r#"<span class="live-dot" aria-hidden="true"></span><span data-i18n="doc_pill">"#
    ));
    assert!(docs_html.contains("Every adapter in crates/agentmesh-core/src/adapters/"));

    let chat_html = reqwest::get(format!("{base}/chat"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(chat_html.contains(r#"name="quantity""#));
    assert!(chat_html.contains(r#"id="chat-reset-btn""#));
    assert!(chat_html.contains(r#"href="tel:0909888123""#));

    let guide_wp: serde_json::Value = client
        .post(format!("{base}/api/v1/guide-chat"))
        .json(&serde_json::json!({ "message": "Nhúng lên WordPress thì sao?" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(guide_wp["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["label"].as_str().unwrap_or("").contains("Tab 4")));

    // Security & edge-case regressions: SVG XSS rejection, CSP sandbox on /uploads, order qty bounds, HITL clean truncation, active_preset persistence
    fn b64_encode(input: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in input.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
            let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(if chunk.len() > 1 {
                TABLE[((n >> 6) & 63) as usize] as char
            } else {
                '='
            });
            out.push(if chunk.len() > 2 {
                TABLE[(n & 63) as usize] as char
            } else {
                '='
            });
        }
        out
    }
    for evil_svg in [
        r#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="10" height="10" onclick="alert(1)"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" onload ="alert(1)"></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><animate onbegin="alert(1)" attributeName="x"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><foreignObject><body>x</body></foreignObject></svg>"#,
        r#"<svg xmlns:s="http://www.w3.org/2000/svg"><s:script>alert(1)</s:script></svg>"#,
        r#"<svg xmlns:s="http://www.w3.org/2000/svg"><s:foreignObject><s:iframe src="x"/></s:foreignObject></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><a href="&#106;avascript:alert(1)"><text>x</text></a></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><a xlink:href="&#x6a;avascript:alert(1)"><text>x</text></a></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><rect width="10"onload="alert(1)"/></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><image href="data:image/svg+xml;base64,PHN2ZyBvbmxvYWQ9YWxlcnQoMSk+PC9zdmc+"/></svg>"#,
        r#"<!DOCTYPE svg [<!ENTITY xxe "boom">]><svg xmlns="http://www.w3.org/2000/svg"><text>&xxe;</text></svg>"#,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><style>@import url("https://evil.test/x.css");</style></svg>"#,
    ] {
        let b64 = b64_encode(evil_svg.as_bytes());
        let resp = client
            .post(format!("{base}/api/v1/workspace/media/upload"))
            .json(&serde_json::json!({
                "filename": "evil.svg",
                "content_type": "image/svg+xml",
                "data_base64": b64
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(
            resp.status(),
            400,
            "Expected SVG XSS payload to be rejected: {evil_svg}"
        );
    }

    let uploaded_resp = reqwest::get(format!("{base}{up_path}")).await.unwrap();
    assert_eq!(uploaded_resp.status(), 200);
    let csp = uploaded_resp
        .headers()
        .get("content-security-policy")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        csp.contains("sandbox"),
        "Missing sandbox CSP on /uploads: {csp}"
    );
    assert_eq!(
        uploaded_resp
            .headers()
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );

    // Order quantity bounds validation (prevent u32 wraparound & zero qty)
    for bad_qty in [0u64, 1000u64, 4_294_967_296u64] {
        let bad_ord = client
            .post(format!("{base}/api/v1/workspace/orders"))
            .json(&serde_json::json!({
                "customer_name": "Tester",
                "phone": "0909123456",
                "sku": "POLO-01",
                "quantity": bad_qty
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(
            bad_ord.status(),
            400,
            "Expected quantity={bad_qty} to be rejected"
        );
    }

    // HITL title must never truncate mid-[REDACTED_PHONE] token
    let _hitl_chat: serde_json::Value = client
        .post(format!("{base}/api/v1/chat"))
        .json(&serde_json::json!({
            "message": "Đơn của mình giao chậm, cho xin giảm giá 20% nhé, SĐT mình 0909123456"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let hitl_list: serde_json::Value = reqwest::get(format!("{base}/api/v1/hitl"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    for item in hitl_list["items"].as_array().unwrap() {
        let title = item["title"].as_str().unwrap_or("");
        assert!(
            !title.contains("[REDACTED_PHO") || title.contains("[REDACTED_PHONE]"),
            "HITL title truncated mid-token: {title}"
        );
    }

    // active_preset persists in profile even after catalog is emptied
    let _ = client
        .post(format!("{base}/api/v1/workspace/catalog/preset"))
        .json(&serde_json::json!({ "preset": "coffee_shop" }))
        .send()
        .await
        .unwrap();
    let prof_after: serde_json::Value = reqwest::get(format!("{base}/api/v1/workspace/profile"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(prof_after["active_preset"].as_str(), Some("coffee_shop"));

    // Partial profile update must preserve tagline, greeting, accent_color, active_preset
    // and sync old shop_name inside preset greeting when renamed
    let custom_prof: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/profile"))
        .json(&serde_json::json!({
            "shop_name": "Tiệm Mây",
            "tagline": "Cà phê đặc sản rang mộc",
            "hotline": "0908 111 222",
            "greeting": "Xin chào! Mình là Trợ lý của Tiệm Mây, mời bạn xem menu!",
            "accent_color": "#7c3aed",
            "active_preset": "coffee_shop"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(custom_prof["accent_color"], "#7c3aed");

    let partial_prof: serde_json::Value = client
        .post(format!("{base}/api/v1/workspace/profile"))
        .json(&serde_json::json!({
            "shop_name": "Tiệm Gió Mới",
            "hotline": "0908 999 888"
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(partial_prof["shop_name"], "Tiệm Gió Mới");
    assert_eq!(partial_prof["hotline"], "0908 999 888");
    assert_eq!(partial_prof["tagline"], "Cà phê đặc sản rang mộc");
    assert_eq!(partial_prof["accent_color"], "#7c3aed");
    assert_eq!(partial_prof["active_preset"], "coffee_shop");
    assert_eq!(
        partial_prof["greeting"],
        "Xin chào! Mình là Trợ lý của Tiệm Gió Mới, mời bạn xem menu!"
    );

    // Clean safe SVG upload must still succeed
    let safe_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="#2563eb"/></svg>"##;
    let safe_svg_resp = client
        .post(format!("{base}/api/v1/workspace/media/upload"))
        .json(&serde_json::json!({
            "filename": "clean.svg",
            "content_type": "image/svg+xml",
            "data_base64": b64_encode(safe_svg.as_bytes())
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(safe_svg_resp.status(), 200);

    assert!(chat_html.contains(r#"id="chat-notice""#));
    assert!(docs_html.contains(r#"data-i18n-html="s1_li1""#));
    let app_js = reqwest::get(format!("{base}/assets/app.js"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(app_js.contains("window.__amShopProfile"));

    server.abort();
}
