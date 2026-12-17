//! Prometheus OpenMetrics /metrics Exporter for AgentMeshRuntime.

use agentmesh_core::runtime::AgentMeshRuntime;

pub fn render_prometheus_metrics(rt: &AgentMeshRuntime) -> String {
    let roi = rt.roi.summary(&rt.default_tenant.tenant_id);
    let (chain_valid, audit_count) = rt.audit.verify_chain();
    let mcp_calls = rt.mcp.inspector.recent(200).len();
    let workflows = rt.workflows.list().len();
    let hitl_pending = rt
        .hitl
        .list()
        .iter()
        .filter(|i| format!("{:?}", i.state) == "NeedsApproval")
        .count();
    let enabled_features = rt.registry.enabled_count();

    format!(
        "# HELP agentmesh_features_enabled Total enabled enterprise capabilities (out of 50)\n\
         # TYPE agentmesh_features_enabled gauge\n\
         agentmesh_features_enabled {enabled_features}\n\
         # HELP agentmesh_roi_total_value_usd Cumulative business value attributed in USD\n\
         # TYPE agentmesh_roi_total_value_usd counter\n\
         agentmesh_roi_total_value_usd {:.2}\n\
         # HELP agentmesh_roi_llm_cost_usd Cumulative LLM token spend in USD\n\
         # TYPE agentmesh_roi_llm_cost_usd counter\n\
         agentmesh_roi_llm_cost_usd {:.4}\n\
         # HELP agentmesh_roi_hours_saved Total operator hours saved\n\
         # TYPE agentmesh_roi_hours_saved counter\n\
         agentmesh_roi_hours_saved {:.2}\n\
         # HELP agentmesh_audit_entries_total Immutable audit ledger entries\n\
         # TYPE agentmesh_audit_entries_total counter\n\
         agentmesh_audit_entries_total {audit_count}\n\
         # HELP agentmesh_audit_chain_intact Whether SHA-256 chain verification passes (1=true)\n\
         # TYPE agentmesh_audit_chain_intact gauge\n\
         agentmesh_audit_chain_intact {}\n\
         # HELP agentmesh_mcp_calls_recorded Recent MCP chatbot intervention tool calls\n\
         # TYPE agentmesh_mcp_calls_recorded gauge\n\
         agentmesh_mcp_calls_recorded {mcp_calls}\n\
         # HELP agentmesh_workflows_total Durable DAG workflows tracked\n\
         # TYPE agentmesh_workflows_total gauge\n\
         agentmesh_workflows_total {workflows}\n\
         # HELP agentmesh_hitl_pending_items Pending HITL triage approvals\n\
         # TYPE agentmesh_hitl_pending_items gauge\n\
         agentmesh_hitl_pending_items {hitl_pending}\n",
        roi.total_value_usd,
        roi.total_llm_cost_usd,
        roi.total_hours_saved,
        if chain_valid { 1 } else { 0 },
    )
}
