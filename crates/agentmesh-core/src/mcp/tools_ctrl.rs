//! Feature #48: 14 Orchestration Control & Chatbot Intervention MCP Tools.

use std::sync::Arc;

use serde_json::{json, Value};

use crate::a2a::{
    evals::evaluate_agent_output,
    hitl::{HitlQueue, TriageState},
    router::DelegationRouter,
    steering::SteeringController,
    workflow::WorkflowEngine,
};
use crate::adapters::{roi::RoiAnalyticsAdapter, sdk::AdapterRegistry};
use crate::governance::audit::AuditLedger;
use crate::kernel::{registry::CapabilityRegistry, tenant::TenantContext};
use crate::mcp::protocol::McpToolDef;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone)]
pub struct ControlToolsContext {
    pub router: Arc<DelegationRouter>,
    pub workflows: Arc<WorkflowEngine>,
    pub hitl: Arc<HitlQueue>,
    pub steering: Arc<SteeringController>,
    pub audit: Arc<AuditLedger>,
    pub roi: Arc<RoiAnalyticsAdapter>,
    pub registry: Arc<CapabilityRegistry>,
    pub adapters: Arc<AdapterRegistry>,
}

pub fn control_tool_definitions() -> Vec<McpToolDef> {
    vec![
        c(
            "a2a_dispatch",
            "Dispatch multi-agent A2A task across CustomerCare, Research, Sales & Ops agents",
            "a2a:dispatch",
            json!({"type":"object","properties":{"prompt":{"type":"string"},"message_id":{"type":"string"}},"required":["prompt"]}),
        ),
        c(
            "a2a_get_task",
            "Inspect an A2A task state, history & delegation trace",
            "read:*",
            json!({"type":"object","properties":{"task_id":{"type":"string"}},"required":["task_id"]}),
        ),
        c(
            "a2a_cancel_task",
            "Cancel an A2A task by ID",
            "a2a:dispatch",
            json!({"type":"object","properties":{"task_id":{"type":"string"}},"required":["task_id"]}),
        ),
        c(
            "workflow_start",
            "Start a Temporal-style Durable DAG Enterprise Workflow",
            "workflow:write",
            json!({"type":"object","properties":{"name":{"type":"string"},"pause_at_step":{"type":"integer"}},"required":["name"]}),
        ),
        c(
            "workflow_pause",
            "Pause an active Durable DAG Workflow run with reason",
            "workflow:write",
            json!({"type":"object","properties":{"run_id":{"type":"string"},"reason":{"type":"string"}},"required":["run_id"]}),
        ),
        c(
            "workflow_steer_resume",
            "Inject operator/chatbot steering prompt into paused workflow and resume",
            "workflow:steer",
            json!({"type":"object","properties":{"run_id":{"type":"string"},"instruction":{"type":"string"},"hitl_id":{"type":"string"}},"required":["run_id","instruction"]}),
        ),
        c(
            "workflow_list",
            "List recent Durable DAG workflow executions and checkpoints",
            "read:*",
            json!({"type":"object","properties":{}}),
        ),
        c(
            "hitl_list_queue",
            "List Linear-style Human-in-the-Loop Triage & Approval items",
            "read:*",
            json!({"type":"object","properties":{}}),
        ),
        c(
            "hitl_approve_item",
            "Approve a pending HITL triage item (e.g. SLA credit / VIP offer)",
            "hitl:decide",
            json!({"type":"object","properties":{"item_id":{"type":"string"},"note":{"type":"string"}},"required":["item_id"]}),
        ),
        c(
            "hitl_reject_item",
            "Reject a pending HITL triage item with compliance reason",
            "hitl:decide",
            json!({"type":"object","properties":{"item_id":{"type":"string"},"note":{"type":"string"}},"required":["item_id"]}),
        ),
        c(
            "audit_verify_chain",
            "Verify SHA-256 hash-chain integrity across the immutable Audit Ledger",
            "read:*",
            json!({"type":"object","properties":{}}),
        ),
        c(
            "roi_get_summary",
            "Get cumulative Business ROI, USD value created, hours saved & LLM cost",
            "read:*",
            json!({"type":"object","properties":{}}),
        ),
        c(
            "eval_run_check",
            "Evaluate an agent reply for keyword groundedness, PII safety & latency",
            "read:*",
            json!({"type":"object","properties":{"case_name":{"type":"string"},"output":{"type":"string"},"keywords":{"type":"array","items":{"type":"string"}}},"required":["output"]}),
        ),
        c(
            "feature_list_catalog",
            "Inspect all 50 Enterprise capabilities and toggle state",
            "read:*",
            json!({"type":"object","properties":{"toggle_slug":{"type":"string"},"enabled":{"type":"boolean"}}}),
        ),
    ]
}

pub fn execute_control_tool(
    ctx: &ControlToolsContext,
    tenant: &TenantContext,
    name: &str,
    args: &Value,
) -> Option<MeshResult<Value>> {
    let res = match name {
        "a2a_dispatch" => {
            let prompt = args["prompt"].as_str().unwrap_or("");
            let mid = args["message_id"].as_str();
            ctx.router
                .dispatch(tenant, prompt, mid, None)
                .map(|t| serde_json::to_value(t).unwrap_or(Value::Null))
        }
        "a2a_get_task" => {
            let tid = args["task_id"].as_str().unwrap_or("");
            ctx.router
                .store
                .get(tid)
                .map(|t| serde_json::to_value(t).unwrap_or(Value::Null))
        }
        "a2a_cancel_task" => {
            let tid = args["task_id"].as_str().unwrap_or("");
            ctx.router
                .store
                .cancel(tid)
                .map(|t| serde_json::to_value(t).unwrap_or(Value::Null))
        }
        "workflow_start" => {
            let wname = args["name"].as_str().unwrap_or("sla-credit-mitigation");
            let pause = args["pause_at_step"].as_u64().map(|v| v as usize);
            let run = ctx
                .workflows
                .start_enterprise_playbook(&tenant.tenant_id, wname, pause);
            Ok(serde_json::to_value(run).unwrap_or(Value::Null))
        }
        "workflow_pause" => {
            let rid = args["run_id"].as_str().unwrap_or("");
            let reason = args["reason"].as_str().unwrap_or("Paused via MCP chatbot");
            ctx.workflows
                .pause(rid, reason)
                .map(|r| serde_json::to_value(r).unwrap_or(Value::Null))
        }
        "workflow_steer_resume" => {
            let rid = args["run_id"].as_str().unwrap_or("");
            let instr = args["instruction"]
                .as_str()
                .unwrap_or("Proceed with policy-compliant resolution");
            let hid = args["hitl_id"].as_str();
            ctx.steering
                .steer_workflow(rid, instr, hid)
                .map(|r| serde_json::to_value(r).unwrap_or(Value::Null))
        }
        "workflow_list" => Ok(json!({ "runs": ctx.workflows.list() })),
        "hitl_list_queue" => Ok(json!({ "items": ctx.hitl.list() })),
        "hitl_approve_item" => {
            let iid = args["item_id"].as_str().unwrap_or("");
            let note = args["note"].as_str().or(Some("Approved via MCP chatbot"));
            ctx.hitl
                .decide(iid, TriageState::Approved, note)
                .map(|i| serde_json::to_value(i).unwrap_or(Value::Null))
        }
        "hitl_reject_item" => {
            let iid = args["item_id"].as_str().unwrap_or("");
            let note = args["note"].as_str().or(Some("Rejected via MCP chatbot"));
            ctx.hitl
                .decide(iid, TriageState::Rejected, note)
                .map(|i| serde_json::to_value(i).unwrap_or(Value::Null))
        }
        "audit_verify_chain" => {
            let (valid, count) = ctx.audit.verify_chain();
            Ok(json!({ "chain_valid": valid, "entries": count }))
        }
        "roi_get_summary" => {
            Ok(serde_json::to_value(ctx.roi.summary(&tenant.tenant_id)).unwrap_or(Value::Null))
        }
        "eval_run_check" => {
            let case = args["case_name"].as_str().unwrap_or("ad-hoc-mcp-eval");
            let output = args["output"].as_str().unwrap_or("");
            if output.trim().is_empty() {
                Err(MeshError::Validation("output is required".into()))
            } else {
                let kws: Vec<String> = args["keywords"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_str().map(ToString::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let kw_refs: Vec<&str> = kws.iter().map(String::as_str).collect();
                let rep = evaluate_agent_output(case, output, &kw_refs, 12, 1000);
                Ok(serde_json::to_value(rep).unwrap_or(Value::Null))
            }
        }
        "feature_list_catalog" => {
            if let Some(slug) = args["toggle_slug"].as_str() {
                let en = args["enabled"].as_bool().unwrap_or(true);
                ctx.registry
                    .set_enabled(slug, en)
                    .map(|f| json!({ "updated": f }))
            } else {
                let list = ctx.registry.list();
                Ok(json!({
                    "total": list.len(),
                    "enabled": ctx.registry.enabled_count(),
                    "adapters": ctx.adapters.list_metadata(),
                    "features": list
                }))
            }
        }
        _ => return None,
    };
    Some(res)
}

fn c(name: &str, desc: &str, scope: &str, schema: Value) -> McpToolDef {
    McpToolDef {
        name: name.into(),
        description: desc.into(),
        input_schema: schema,
        required_scope: scope.into(),
    }
}
