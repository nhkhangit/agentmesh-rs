use std::fs;
use std::path::PathBuf;

use serde_json::json;

use agentmesh_core::adapters::rag::{fold_vietnamese, HybridRagAdapter};
use agentmesh_core::workspace::{
    answer_guide_question, build_wordpress_plugin_zip, format_vnd, render_preset_visual_svg,
    validate_public_http_url, CatalogItem, ChatLogEntry, CustomHttpTool, FacebookConfig,
    ShopProfile, TelegramConfig, WorkspaceStore, ZaloConfig,
};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("agentmesh_ws_test_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn order_ids_survive_deletion_retention_and_legacy_duplicates() {
    let ws = WorkspaceStore::new(None);
    let mut ids = std::collections::HashSet::new();
    for i in 0..205 {
        let order = ws.create_order("Hoa", "0900000000", "POLO-01", 1, "");
        assert!(ids.insert(order.order_id.clone()));
        if i == 5 {
            assert!(ws.delete_order(&ws.list_orders()[2].order_id));
        }
    }
    assert_eq!(ws.list_orders().len(), 200);

    let dir = temp_dir("duplicate_orders");
    let mut legacy = ws.list_orders();
    legacy.truncate(3);
    legacy[0].order_id = "DH-0301".into();
    legacy[1].order_id = "DH-0301".into();
    legacy[2].order_id = "DH-0301-2".into();
    fs::write(
        dir.join("orders.json"),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();
    let path = dir.to_str().unwrap();
    let loaded = WorkspaceStore::new(Some(path));
    let orders = loaded.list_orders();
    assert_eq!(orders[0].order_id, "DH-0301");
    assert_eq!(orders[1].order_id, "DH-0301-3");
    assert_eq!(orders[2].order_id, "DH-0301-2");
    loaded.update_order_status("DH-0301-3", "done").unwrap();
    assert!(loaded.delete_order("DH-0301"));
    let after = WorkspaceStore::new(Some(path)).list_orders();
    assert_eq!(after.len(), 2);
    assert_eq!(after[0].order_id, "DH-0301-3");
    assert_eq!(after[0].status, "hoan_tat");
    assert_eq!(after[1].status, "moi");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn test_vietnamese_rag_csv_persistence_and_ssrf_guard() {
    assert_eq!(
        fold_vietnamese("Áo Polo Đổi Trả 7 Ngày"),
        "ao polo doi tra 7 ngay"
    );

    let dir = temp_dir("persist");
    let dir_str = dir.to_string_lossy().to_string();

    let ws = WorkspaceStore::new(Some(&dir_str));
    let imported = ws
        .import_csv(
            "sku,name,price_vnd,stock,category,notes\nTS-99,Trà Sữa Ô Long,45000,30,F&B,Ít đá\n",
        )
        .unwrap();
    assert_eq!(imported, 1);

    // Reload from disk and verify CSV product survived restart
    let ws2 = WorkspaceStore::new(Some(&dir_str));
    let hits = ws2.search_catalog("tra sua", 5);
    assert!(hits
        .iter()
        .any(|p| p.sku == "TS-99" && p.price_vnd == 45000));

    // Verify Vietnamese accent-insensitive RAG search
    let rag = HybridRagAdapter::new_seeded();
    let (_, docs) = ws2.load_preset("fashion_shop", "acme-enterprise");
    rag.replace_tenant_docs("acme-enterprise", docs);
    let rag_hits = rag.query(
        "acme-enterprise",
        "research_analyst",
        "chinh sach doi tra",
        2,
    );
    assert!(!rag_hits.is_empty());
    assert!(fold_vietnamese(&rag_hits[0].title).contains("doi tra"));

    // Verify SSRF blocks loopback, private, and cloud metadata IPs
    assert!(validate_public_http_url("http://127.0.0.1:8090/health").is_err());
    assert!(validate_public_http_url("http://localhost:3000/api").is_err());
    assert!(validate_public_http_url("http://10.0.0.5/internal").is_err());
    assert!(validate_public_http_url("http://169.254.169.254/latest/meta-data/").is_err());
    assert!(validate_public_http_url("https://httpbin.org/get?order={{order_id}}").is_ok());

    // Verify custom REST-to-MCP tool registration & persistence
    let tool = ws2
        .register_custom_tool(CustomHttpTool {
            name: "httpbin_order_check".into(),
            description: "Check external order endpoint".into(),
            method: "GET".into(),
            url_template: "https://httpbin.org/get?order={{order_id}}".into(),
            required_scope: "read:*".into(),
            requires_approval: false,
            sample_args: json!({}),
        })
        .unwrap();
    assert_eq!(tool.name, "httpbin_order_check");

    let ws3 = WorkspaceStore::new(Some(&dir_str));
    assert_eq!(ws3.list_custom_tools().len(), 1);
    assert_eq!(ws3.custom_mcp_definitions().len(), 1);

    // Verify 4th preset (spa_clinic), single item quick add (auto SKU), and Guide Chatbot responses
    let (spa_items, spa_docs) = ws3.load_preset("spa_clinic", "acme-enterprise");
    assert!(spa_items.iter().any(|i| i.sku == "SPA-SKIN-01"));
    assert!(!spa_docs.is_empty());

    let added = ws3.add_single_item(CatalogItem {
        sku: String::new(),
        name: "Kem Chống Nắng Nâng Tone".into(),
        price_vnd: 280000,
        stock: 15,
        category: String::new(),
        notes: String::new(),
        image_url: String::new(),
    });
    assert!(added.sku.starts_with("SP-"));
    assert_eq!(added.category, "Sản phẩm");

    let guide_web = answer_guide_question(
        "Nhúng bot lên Website thế nào?",
        "https://geometal.store/agentmesh",
    );
    assert!(guide_web["reply"].as_str().unwrap().contains("widget.js"));
    assert!(!guide_web["actions"].as_array().unwrap().is_empty());

    let guide_qr = answer_guide_question(
        "Không có website dùng Zalo / QR sao?",
        "https://geometal.store/agentmesh",
    );
    assert!(guide_qr["reply"].as_str().unwrap().contains("/chat"));

    let guide_mcp = answer_guide_question(
        "Kỹ sư nối API / MCP dùng ra sao?",
        "https://geometal.store/agentmesh",
    );
    assert!(guide_mcp["reply"].as_str().unwrap().contains("/mcp"));

    // Verify precision Vietnamese catalog search, VND formatting, ShopProfile, Order & ChatLog persistence, and Delete
    assert_eq!(format_vnd(289000), "289.000đ");
    ws3.load_preset("fashion_shop", "acme-enterprise");
    let polo_hits = ws3.search_catalog("Áo polo giá bao nhiêu và còn hàng không?", 5);
    assert_eq!(polo_hits.len(), 1);
    assert_eq!(polo_hits[0].sku, "POLO-01");

    ws3.load_preset("coffee_shop", "acme-enterprise");
    let coffee_hits = ws3.search_catalog("Cà phê muối giá bao nhiêu?", 5);
    assert_eq!(coffee_hits.len(), 1);
    assert_eq!(coffee_hits[0].sku, "CF-MUOI");

    assert!(ws3.delete_catalog_item("TS-OLONG"));
    assert_eq!(ws3.list_catalog().len(), 1);
    assert!(rag.delete_doc("acme-enterprise", "SHOP-SHIP-01"));

    let prof = ws3.set_profile(ShopProfile {
        shop_name: "Tiệm Trà Mây".into(),
        tagline: "Trà ngon mỗi ngày".into(),
        hotline: "0911 222 333".into(),
        greeting: String::new(),
        accent_color: "#0284c7".into(),
        active_preset: String::new(),
    });
    assert_eq!(prof.shop_name, "Tiệm Trà Mây");
    assert_eq!(prof.active_preset, "coffee_shop");

    let ord = ws3.create_order("Chị Hoa", "0911222333", "CF-MUOI", 2, "Ít đường");
    assert!(ord.order_id.starts_with("DH-"));
    assert_eq!(ord.price_vnd, 78000);
    let updated = ws3.update_order_status(&ord.order_id, "confirmed").unwrap();
    assert_eq!(updated.status, "da_goi");

    ws3.record_chat_log(ChatLogEntry {
        log_id: "LOG-1".into(),
        created_at: "2026-12-18T12:00:00Z".into(),
        message_redacted: "Cà phê muối [PHONE]".into(),
        reply_preview: "Dạ 39.000đ".into(),
        matched_skus: vec!["CF-MUOI".into()],
        pii_redacted: 1,
        hitl_created: None,
        latency_ms: 1,
        channel: "workspace.chat".into(),
    });
    let logs = ws3.list_chat_logs(10);
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].channel, "workspace.chat");

    // Verify WordPress Plugin ZIP builder & Zalo OA config + webhook signature check
    let wp_zip = build_wordpress_plugin_zip("https://geometal.store/agentmesh", "Shop Nắng");
    assert_eq!(&wp_zip[0..4], b"PK\x03\x04");
    let wp_str = String::from_utf8_lossy(&wp_zip);
    assert!(wp_str.contains("agentmesh-chat/agentmesh-chat.php"));
    assert!(wp_str.contains("https://geometal.store/agentmesh"));

    let guide_wp = answer_guide_question(
        "Nhúng lên WordPress thì sao?",
        "https://geometal.store/agentmesh",
    );
    assert!(guide_wp["reply"].as_str().unwrap().contains("WordPress"));

    let zpub = ws3.set_zalo_config(ZaloConfig {
        oa_id: "3249000111".into(),
        access_token: Some("zalo-tok-12345678".into()),
        secret_key: Some("my-secret".into()),
        auto_reply: true,
    });
    assert!(zpub.has_access_token);
    assert_eq!(zpub.token_hint, "zalo...5678");
    for token in ["12345678", "abcđêố123456789"] {
        let preview = WorkspaceStore::new(None).set_zalo_config(ZaloConfig {
            access_token: Some(token.into()),
            ..ZaloConfig::default()
        });
        assert_eq!(preview.token_hint, "****");
    }
    assert!(zpub.has_secret_key);
    assert!(!ws3.verify_zalo_signature("app1", "{}", "100", Some("mac=badhex")));

    // Verify Telegram Bot & Facebook Messenger configs, webhook tokens, and HMAC-SHA256 signatures
    let tg_pub = ws3.set_telegram_config(TelegramConfig {
        bot_token: Some("74000000:AAF_SECRET".into()),
        bot_username: "@shop_bot".into(),
        secret_token: "my-tg-sec".into(),
        auto_reply: true,
    });
    assert!(tg_pub.has_bot_token);
    assert_eq!(tg_pub.bot_username, "shop_bot");
    assert!(ws3.verify_telegram_secret(Some("my-tg-sec")));
    assert!(!ws3.verify_telegram_secret(Some("wrong")));

    let fb_pub = ws3.set_facebook_config(FacebookConfig {
        page_id: "100200300".into(),
        page_access_token: Some("EAAG_TOKEN_123456".into()),
        app_secret: Some("fb-app-secret".into()),
        verify_token: "agentmesh-fb-verify".into(),
        auto_reply: true,
    });
    assert!(fb_pub.has_page_token);
    assert!(ws3.verify_facebook_hub_token("agentmesh-fb-verify"));
    assert!(!ws3.verify_facebook_hub_token("wrong"));
    assert!(!ws3.verify_facebook_signature("{}", Some("sha256=deadbeef")));

    let guide_tg = answer_guide_question(
        "Gắn lên Telegram thì sao?",
        "https://geometal.store/agentmesh",
    );
    assert!(guide_tg["reply"].as_str().unwrap().contains("@BotFather"));
    let guide_fb = answer_guide_question(
        "Gắn lên Facebook Messenger sao?",
        "https://geometal.store/agentmesh",
    );
    assert!(guide_fb["reply"].as_str().unwrap().contains("Messenger"));

    // Verify Rich-Media Visual Catalog, Preset SVG, Upload & Security Guards (v0.112.0)
    assert!(render_preset_visual_svg("polo-01.svg").is_some());
    assert!(render_preset_visual_svg("size-chart.svg").is_some());

    let csv_img = ws3
        .import_csv("sku,name,price_vnd,stock,category,notes,image_url\nTEST-IMG,Mẫu Test Ảnh,199000,12,Áo,Có ảnh minh họa,/api/v1/media/preset/polo-01.svg\n")
        .unwrap();
    assert_eq!(csv_img, 1);
    let img_hit = ws3.search_catalog("Mẫu Test Ảnh", 2);
    assert_eq!(img_hit[0].image_url, "/api/v1/media/preset/polo-01.svg");

    let png_b64 = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
    let (fid, mime, sz) = ws3
        .save_uploaded_media_base64("sample.png", "image/png", png_b64)
        .unwrap();
    assert_eq!(mime, "image/png");
    assert!(sz > 20);
    assert!(fid.ends_with(".png"));
    assert!(ws3.get_uploaded_media(&fid).is_some());
    assert!(ws3.get_uploaded_media("../etc/passwd").is_none());
    assert!(ws3
        .save_uploaded_media_base64(
            "bad.svg",
            "image/svg+xml",
            "PHN2Zz48c2NyaXB0PmFsZXJ0KDEpPC9zY3JpcHQ+PC9zdmc+"
        )
        .is_err());

    let updated = ws3
        .update_catalog_item_image("TEST-IMG", &format!("/uploads/{fid}"))
        .unwrap();
    assert_eq!(updated.image_url, format!("/uploads/{fid}"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn all_preset_visual_svgs_are_valid_xml() {
    let slugs = [
        "polo-01",
        "jean-02",
        "vay-03",
        "size-chart",
        "cf-muoi",
        "ts-olong",
        "cafe-menu",
        "spa-skin-01",
        "spa-mass-02",
        "spa-guide",
        "ent-seat-100",
        "sme-starter",
        "b2b-arch",
    ];
    for slug in slugs {
        let svg = agentmesh_core::workspace::render_preset_visual_svg(slug)
            .unwrap_or_else(|| panic!("missing preset svg for {slug}"));
        assert!(svg.starts_with("<svg"), "{slug} does not start with <svg");
        assert!(svg.ends_with("</svg>"), "{slug} does not end with </svg>");
        for (idx, _) in svg.match_indices('&') {
            let tail = &svg[idx..];
            assert!(
                tail.starts_with("&amp;")
                    || tail.starts_with("&lt;")
                    || tail.starts_with("&gt;")
                    || tail.starts_with("&quot;")
                    || tail.starts_with("&apos;"),
                "unescaped '&' in {slug} SVG near: {}",
                &tail[..tail.len().min(24)]
            );
        }
    }
}

#[test]
fn catalog_csv_handles_excel_and_commits_only_valid_batches() {
    let ws = WorkspaceStore::new(None);
    let source = concat!(
        "\u{feff}sku,name,price_vnd,stock,category,notes,image_url\r\n",
        "CF-01,\"Cà phê, sữa\",35.000đ,0,Đồ uống,\"Đá, sữa\n\"\"đặc\"\"\",/uploads/coffee.webp\r\n",
        "CF-02,Trà,\"25,000\",10,Đồ uống,Ít đá,\r\n",
    );
    for _ in 0..2 {
        assert_eq!(ws.import_csv(source).unwrap(), 2);
    }
    let before = ws.list_catalog();
    assert!(before.iter().all(|item| !item.sku.contains("sku")));
    assert_eq!(before.iter().filter(|item| item.sku == "CF-01").count(), 1);
    let item = before.iter().find(|item| item.sku == "CF-01").unwrap();
    assert_eq!(item.name, "Cà phê, sữa");
    assert_eq!(item.stock, 0);
    assert_eq!(item.price_vnd, 35000);
    assert_eq!(item.notes, "Đá, sữa\n\"đặc\"");
    assert_eq!(item.image_url, "/uploads/coffee.webp");
    let tea = before.iter().find(|item| item.sku == "CF-02").unwrap();
    assert_eq!(tea.price_vnd, 25000);
    assert_eq!(tea.notes, "Ít đá");
    for invalid in [
        "A,Mẫu,-1",
        "B,Test,nan",
        "C,T,5,-1",
        "D,T,3.5",
        ",T,10",
        "E,,5",
    ] {
        let input = format!("CF-01,Khác,1000\n{invalid}\n");
        assert!(ws.import_csv(&input).is_err());
        assert_eq!(json!(ws.list_catalog()), json!(before));
    }
}
