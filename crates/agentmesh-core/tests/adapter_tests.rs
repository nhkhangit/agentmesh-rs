use std::sync::Arc;

use serde_json::json;

use agentmesh_core::adapters::{
    cache::TenantResponseCache,
    chunker::index_markdown_into_rag,
    crm::CrmAdapter,
    diff::compute_json_diff,
    erp::ErpAdapter,
    helpdesk::HelpdeskAdapter,
    metrics::AdapterTelemetry,
    notifier::NotifierAdapter,
    openapi::OpenApiHttpAdapter,
    rag::HybridRagAdapter,
    roi::RoiAnalyticsAdapter,
    sdk::{AdapterRegistry, EnterpriseAdapter},
    sql_sandbox::SqlSandboxAdapter,
};
use agentmesh_core::governance::resilience::CircuitBreakerRegistry;
use agentmesh_core::kernel::tenant::TenantContext;

#[tokio::test]
async fn test_all_enterprise_adapters_and_safety_guards() {
    let tenant = TenantContext::enterprise_default();
    let crm = Arc::new(CrmAdapter::new_seeded());
    let erp = Arc::new(ErpAdapter::new_seeded());
    let rag = Arc::new(HybridRagAdapter::new_seeded());
    let breakers = Arc::new(CircuitBreakerRegistry::new(2, 500));
    let openapi = Arc::new(OpenApiHttpAdapter::new(vec!["127.0.0.1".into()], breakers));
    let sql = Arc::new(SqlSandboxAdapter::new(crm.clone(), erp.clone()));
    let notifier = Arc::new(NotifierAdapter::default());
    let helpdesk = Arc::new(HelpdeskAdapter::new_seeded());
    let roi = Arc::new(RoiAnalyticsAdapter::new());

    let reg = AdapterRegistry::new();
    for a in [
        crm.clone() as Arc<dyn EnterpriseAdapter>,
        erp.clone(),
        rag.clone(),
        openapi.clone(),
        sql.clone(),
        notifier.clone(),
        helpdesk.clone(),
        roi.clone(),
    ] {
        reg.register(a);
    }
    assert_eq!(reg.list_metadata().len(), 8);

    // CRM & ERP
    let acc = crm.get_redacted("ACC-901").unwrap();
    assert!(acc.primary_contact_email.contains("[REDACTED_EMAIL]"));
    assert!(erp.lookup_order("ORD-1001").unwrap().sla_breached);

    // Chunker + Hybrid RAG + ACL isolation
    let n = index_markdown_into_rag(
        &rag,
        "DOC-RUN",
        &tenant.tenant_id,
        vec!["support_agent".into()],
        "kb://runbook.md",
        "# Customs Escalation\nCustoms delay triggers P1 ticket.",
    );
    assert_eq!(n, 1);
    let hits = rag.query(&tenant.tenant_id, "support_agent", "customs SLA", 3);
    assert!(!hits.is_empty());
    let cross_tenant = rag.query(&tenant.tenant_id, "viewer", "board governance", 3);
    assert!(cross_tenant.iter().all(|h| h.doc_id != "DOC-SEC-03"));

    // OpenAPI SSRF block
    assert!(openapi
        .validate_target_url("http://169.254.169.254/latest")
        .is_err());

    // SQL Sandbox read-only check
    assert!(sql.execute("DROP TABLE erp_orders", 10).is_err());
    let sql_res = sql.execute("SELECT * FROM erp_orders", 2).unwrap();
    assert_eq!(sql_res["row_count"], 2);

    // Notifier HMAC
    let ntf = notifier
        .dispatch("slack", "#ops", "ORD-1001 delayed")
        .unwrap();
    assert!(ntf.hmac_signature.contains("v1="));

    // Helpdesk escalation
    let esc = helpdesk.escalate("TCK-401", "sre-oncall").unwrap();
    assert_eq!(esc.priority, "P0");

    // ROI
    roi.record(
        &tenant.tenant_id,
        "CustomerCareAgent",
        420.0,
        0.04,
        2.5,
        "support",
    );
    assert!(roi.summary(&tenant.tenant_id).net_roi_percent > 1000.0);

    // Cache, Diff & Telemetry
    let cache = TenantResponseCache::new(60, 16);
    cache.put(&tenant.tenant_id, "k1", json!({"cached": true}));
    assert_eq!(cache.get(&tenant.tenant_id, "k1").unwrap()["cached"], true);
    assert_eq!(cache.stats().hits, 1);

    let diff = compute_json_diff(
        "erp",
        "issue_credit",
        &json!({"status": "delayed_customs"}),
        &json!({"status": "credit_issued_$1250"}),
    );
    assert!(diff.would_mutate);

    let tel = AdapterTelemetry::new();
    tel.record("crm", 4, true);
    tel.record("crm", 12, true);
    assert_eq!(tel.report()[0].p95_ms, 4);
}
