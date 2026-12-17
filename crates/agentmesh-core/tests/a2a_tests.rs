use std::sync::Arc;

use serde_json::json;

use agentmesh_core::a2a::{
    agents::SpecialistFleet,
    evals::evaluate_agent_output,
    hitl::{HitlQueue, TriageState},
    llm_router::LlmRouter,
    models::TaskState,
    playbooks::PlaybookEngine,
    prompts::PromptRegistry,
    router::DelegationRouter,
    sse::A2AServer,
    steering::SteeringController,
    store::A2ATaskStore,
    tracer::TraceCollector,
    workflow::WorkflowEngine,
};
use agentmesh_core::adapters::{
    crm::CrmAdapter, erp::ErpAdapter, helpdesk::HelpdeskAdapter, rag::HybridRagAdapter,
    roi::RoiAnalyticsAdapter,
};
use agentmesh_core::governance::{
    audit::AuditLedger, finops::FinOpsLedger, firewall::PromptFirewall,
};
use agentmesh_core::kernel::{event_bus::EventBus, tenant::TenantContext, wal::WalStore};

#[test]
fn test_a2a_orchestrator_durable_dag_hitl_and_evals() {
    let tenant = TenantContext::enterprise_default();
    let wal = Arc::new(WalStore::in_memory());
    let events = Arc::new(EventBus::new(64, 64));
    let audit = Arc::new(AuditLedger::new(wal.clone()));

    let fleet = SpecialistFleet {
        crm: Arc::new(CrmAdapter::new_seeded()),
        erp: Arc::new(ErpAdapter::new_seeded()),
        rag: Arc::new(HybridRagAdapter::new_seeded()),
        helpdesk: Arc::new(HelpdeskAdapter::new_seeded()),
        roi: Arc::new(RoiAnalyticsAdapter::new()),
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
    let tracer = Arc::new(TraceCollector::default());
    let server = A2AServer {
        router: router.clone(),
        tracer: tracer.clone(),
    };

    // 33. AgentCard
    let card = server.agent_card("http://127.0.0.1:8090");
    assert_eq!(card.skills.len(), 5);

    // 34-36, 45. A2A dispatch + Idempotency + SSE streaming
    let req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "message/send",
        "params": {
            "message": {
                "messageId": "idem-msg-001",
                "role": "ROLE_USER",
                "parts": [{ "text": "Check order ORD-1001 SLA policy and Nova Retail upgrade" }]
            }
        }
    });
    let r1 = server.handle_jsonrpc(&tenant, &req);
    let r2 = server.handle_jsonrpc(&tenant, &req);
    assert_eq!(r1["result"]["id"], r2["result"]["id"]);

    let tid = r1["result"]["id"].as_str().unwrap();
    let get_res = server.handle_jsonrpc(
        &tenant,
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "tasks/get", "params": { "id": tid } }),
    );
    assert_eq!(get_res["result"]["id"], tid);

    let frames = server.stream_request(&tenant, &req);
    assert!(frames.len() >= 3);

    // 37-39. Durable Workflow + HITL + Live Steering
    let wf = Arc::new(WorkflowEngine::new(wal, events));
    let paused = wf.start_enterprise_playbook(&tenant.tenant_id, "sla-credit", Some(2));
    assert_eq!(paused.status, "paused_awaiting_steer");

    let hitl = Arc::new(HitlQueue::new_seeded());
    let steer = SteeringController::new(wf.clone(), hitl.clone());
    let steered = steer
        .steer_workflow(
            &paused.run_id,
            "Cap credit at 10% and auto-notify VP Ops",
            Some("HITL-101"),
        )
        .unwrap();
    assert_eq!(steered.workflow.status, "completed");
    assert!(steered.hitl_synced);
    assert_eq!(hitl.list()[0].state, TriageState::Steered);

    // 40-44. Prompts, Evals, Playbooks, LLM Router, Tracer
    let prompts = PromptRegistry::new_seeded();
    let rendered = prompts
        .render(
            "customer-care-triage",
            &[("order_id", "ORD-1001"), ("company", "Nova Retail")],
        )
        .unwrap();
    assert!(rendered.contains("ORD-1001"));

    let reply_text = r1["result"]["history"][1]["parts"][0]["text"]
        .as_str()
        .unwrap();
    let eval = evaluate_agent_output(
        "ord-1001-e2e",
        reply_text,
        &["ORD-1001", "Nova Retail"],
        15,
        500,
    );
    assert!(eval.passed);

    let pb = PlaybookEngine::new_seeded();
    assert_eq!(pb.match_event("erp.sla_breached").len(), 1);

    let llm = LlmRouter::new_default();
    assert_eq!(llm.select_best(true).name, "local-deterministic");
    assert!(!tracer.recent(5).is_empty());

    // Cancel check
    let can = server.handle_jsonrpc(
        &tenant,
        &json!({ "jsonrpc": "2.0", "id": 3, "method": "tasks/cancel", "params": { "id": tid } }),
    );
    let state: TaskState = serde_json::from_value(can["result"]["state"].clone()).unwrap();
    assert_eq!(state, TaskState::Canceled);
}
