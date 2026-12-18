use std::sync::Arc;

use serde_json::json;

use agentmesh_core::a2a::{
    agents::SpecialistFleet, hitl::HitlQueue, router::DelegationRouter,
    steering::SteeringController, store::A2ATaskStore, workflow::WorkflowEngine,
};
use agentmesh_core::adapters::{
    crm::CrmAdapter, erp::ErpAdapter, helpdesk::HelpdeskAdapter, notifier::NotifierAdapter,
    rag::HybridRagAdapter, roi::RoiAnalyticsAdapter, sdk::AdapterRegistry,
    sql_sandbox::SqlSandboxAdapter,
};
use agentmesh_core::governance::{
    audit::AuditLedger, finops::FinOpsLedger, firewall::PromptFirewall,
};
use agentmesh_core::kernel::{
    event_bus::EventBus, registry::CapabilityRegistry, tenant::TenantContext, wal::WalStore,
};
use agentmesh_core::mcp::{
    config_gen::generate_client_configs, inspector::McpInspector, policy::ChatbotProfile,
    stdio_harness::run_stdio_session, subscriptions::SubscriptionRegistry,
    tools_ctrl::ControlToolsContext, tools_data::DataToolsContext, transport::McpServer,
};

fn build_test_mcp() -> McpServer {
    let wal = Arc::new(WalStore::in_memory());
    let events = Arc::new(EventBus::new(64, 64));
    let crm = Arc::new(CrmAdapter::new_seeded());
    let erp = Arc::new(ErpAdapter::new_seeded());
    let rag = Arc::new(HybridRagAdapter::new_seeded());
    let helpdesk = Arc::new(HelpdeskAdapter::new_seeded());
    let notifier = Arc::new(NotifierAdapter::default());
    let roi = Arc::new(RoiAnalyticsAdapter::new());
    let sql = Arc::new(SqlSandboxAdapter::new(crm.clone(), erp.clone()));
    let audit = Arc::new(AuditLedger::new(wal.clone()));

    let fleet = SpecialistFleet {
        crm: crm.clone(),
        erp: erp.clone(),
        rag: rag.clone(),
        helpdesk: helpdesk.clone(),
        roi: roi.clone(),
        audit: audit.clone(),
    };
    let router = Arc::new(DelegationRouter {
        fleet,
        store: Arc::new(A2ATaskStore::new(wal.clone())),
        firewall: PromptFirewall::default(),
        finops: Arc::new(FinOpsLedger::new()),
        events: events.clone(),
        max_hops: 4,
    });
    let workflows = Arc::new(WorkflowEngine::new(wal, events));
    let hitl = Arc::new(HitlQueue::new_seeded());
    let steering = Arc::new(SteeringController::new(workflows.clone(), hitl.clone()));

    McpServer {
        data_ctx: DataToolsContext {
            crm,
            erp,
            rag,
            sql,
            helpdesk,
            notifier,
        },
        ctrl_ctx: ControlToolsContext {
            router,
            workflows,
            hitl,
            steering,
            audit,
            roi,
            registry: Arc::new(CapabilityRegistry::with_enterprise_catalog()),
            adapters: Arc::new(AdapterRegistry::new()),
        },
        inspector: Arc::new(McpInspector::default()),
        subscriptions: Arc::new(SubscriptionRegistry::new()),
        workspace: None,
    }
}

#[test]
fn test_mcp_2025_03_26_conformance_and_chatbot_intervention() {
    let tenant = TenantContext::enterprise_default();
    let mcp = build_test_mcp();

    // Verify 26 tools registered
    assert_eq!(mcp.list_tools().len(), 26);

    // Config generator check
    let cfgs = generate_client_configs("http://127.0.0.1:8090", "agentmesh");
    assert_eq!(
        cfgs["stdio_claude_desktop"]["mcpServers"]["agentmesh-rs"]["args"][0],
        "mcp-stdio"
    );

    // Stdio roundtrip as CTO admin
    let out = run_stdio_session(
        &mcp,
        &tenant,
        ChatbotProfile::CtoAdmin,
        &[
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"erp_lookup_order","arguments":{"order_id":"ORD-1001"}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"workflow_start","arguments":{"name":"retention","pause_at_step":1}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"resources/read","params":{"uri":"agentmesh://roi/summary"}}),
            json!({"jsonrpc":"2.0","id":6,"method":"prompts/get","params":{"name":"triage_sla_breach","arguments":{"order_id":"ORD-1001"}}}),
            json!({"jsonrpc":"2.0","id":7,"method":"resources/subscribe","params":{"uri":"agentmesh://hitl/queue"}}),
        ],
    );
    assert_eq!(out.len(), 7); // notification produces no response
    assert_eq!(out[0]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(out[1]["result"]["tools"].as_array().unwrap().len(), 26);
    assert_eq!(
        out[2]["result"]["structuredContent"]["order_id"],
        "ORD-1001"
    );
    assert_eq!(
        out[3]["result"]["structuredContent"]["status"],
        "paused_awaiting_steer"
    );

    // Chatbot intervention: steer paused workflow + approve HITL
    let run_id = out[3]["result"]["structuredContent"]["run_id"]
        .as_str()
        .unwrap()
        .to_string();
    let steer_resp = mcp
        .handle_single(
            &tenant,
            ChatbotProfile::OpsCopilot,
            json!({
                "jsonrpc": "2.0",
                "id": 99,
                "method": "tools/call",
                "params": {
                    "name": "workflow_steer_resume",
                    "arguments": { "run_id": run_id, "instruction": "Issue credit via chatbot override", "hitl_id": "HITL-101" }
                }
            }),
        )
        .unwrap();
    assert_eq!(steer_resp["result"]["isError"], false);

    // RBAC scope check: readonly-analyst cannot mutate CRM
    let blocked = mcp
        .handle_single(
            &tenant,
            ChatbotProfile::ReadonlyAnalyst,
            json!({
                "jsonrpc": "2.0",
                "id": 100,
                "method": "tools/call",
                "params": {
                    "name": "crm_upsert_account",
                    "arguments": { "account_id": "X", "company_name": "Y" }
                }
            }),
        )
        .unwrap();
    assert_eq!(blocked["result"]["isError"], true);

    // Subscriptions + Inspector + Batch
    assert_eq!(mcp.subscriptions.active(), vec!["agentmesh://hitl/queue"]);
    assert!(mcp.inspector.recent(10).len() >= 4);
    let batch = mcp
        .handle_payload(
            &tenant,
            ChatbotProfile::CtoAdmin,
            json!([
                {"jsonrpc":"2.0","id":10,"method":"ping"},
                {"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"audit_verify_chain","arguments":{}}}
            ]),
        )
        .unwrap();
    assert_eq!(batch.as_array().unwrap().len(), 2);
}
