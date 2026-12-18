use std::fs;
use std::path::PathBuf;

use serde_json::json;

use agentmesh_core::adapters::rag::{fold_vietnamese, HybridRagAdapter};
use agentmesh_core::workspace::{
    answer_guide_question, validate_public_http_url, CatalogItem, CustomHttpTool, WorkspaceStore,
};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("agentmesh_ws_test_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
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

    let _ = fs::remove_dir_all(&dir);
}
