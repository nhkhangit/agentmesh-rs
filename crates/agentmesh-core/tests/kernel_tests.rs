use std::path::PathBuf;

use agentmesh_core::kernel::{
    config::{ConfigManager, MeshConfig},
    event_bus::EventBus,
    health::HealthController,
    registry::CapabilityRegistry,
    tenant::{TenantContext, TenantTier},
    trace::TraceContext,
    vault::SecretVault,
    wal::WalStore,
};

#[test]
fn test_kernel_features_end_to_end() {
    // 1. Tenant
    let tenant = TenantContext::new("nova-retail", "prod", TenantTier::Enterprise).unwrap();
    assert_eq!(tenant.quotas.max_rpm, 6_000);
    assert!(TenantContext::new("bad tenant!", "ws", TenantTier::Free).is_err());

    // 2. WAL & Snapshot
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "agentmesh_wal_test_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    {
        let wal = WalStore::open(&dir).unwrap();
        wal.append("audit", serde_json::json!({"action": "boot"}))
            .unwrap();
        wal.write_snapshot("meta", &serde_json::json!({"ok": true}))
            .unwrap();
    }
    let reopened = WalStore::open(&dir).unwrap();
    assert_eq!(reopened.read_stream("audit").len(), 1);
    let snap: Option<serde_json::Value> = reopened.load_snapshot("meta").unwrap();
    assert_eq!(snap.unwrap()["ok"], true);
    let _ = std::fs::remove_dir_all(&dir);

    // 3. Config
    let cfg = MeshConfig::default();
    let mgr = ConfigManager::new(cfg).unwrap();
    assert_eq!(mgr.get().mcp_protocol_version, "2025-03-26");

    // 4. Vault (AES-256-GCM)
    let vault = SecretVault::from_passphrase("enterprise-master-passphrase-123");
    let sealed = vault.put("crm_api_key", "secret-token-xyz").unwrap();
    assert_ne!(sealed.ciphertext_b64, "secret-token-xyz");
    assert_eq!(vault.get("crm_api_key").unwrap(), "secret-token-xyz");

    // 5. EventBus
    let bus = EventBus::new(32, 32);
    let mut rx = bus.subscribe();
    bus.publish(
        "ev1",
        "a2a.completed",
        &tenant.tenant_id,
        serde_json::json!({"ok": 1}),
    );
    assert_eq!(bus.recent(Some("a2a."), 5).len(), 1);
    assert_eq!(rx.try_recv().unwrap().topic, "a2a.completed");

    // 6. TraceContext
    let root = TraceContext::new_root();
    let header = root.to_traceparent();
    let parsed = TraceContext::from_traceparent(&header).unwrap();
    assert_eq!(parsed.trace_id, root.trace_id);

    // 7. 50-Feature Registry
    let reg = CapabilityRegistry::with_enterprise_catalog();
    assert_eq!(reg.list().len(), 50);
    assert_eq!(reg.enabled_count(), 50);
    reg.set_enabled("sql-readonly-sandbox", false).unwrap();
    assert_eq!(reg.enabled_count(), 49);

    // 8. Health Controller
    let health = HealthController::new();
    assert!(health.is_ready());
    let mut shut_rx = health.subscribe_shutdown();
    health.begin_drain();
    assert!(!health.is_ready());
    assert!(*shut_rx.borrow_and_update());
}
