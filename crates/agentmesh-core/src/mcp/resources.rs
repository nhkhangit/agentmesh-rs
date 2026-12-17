//! Feature #49: 6 Live MCP Resources & 6 Enterprise Prompts.

use serde_json::{json, Value};

use crate::a2a::models::default_agent_card;
use crate::kernel::tenant::TenantContext;
use crate::mcp::protocol::{McpPromptArg, McpPromptDef, McpResourceDef};
use crate::mcp::tools_ctrl::ControlToolsContext;
use crate::mcp::tools_data::DataToolsContext;
use crate::{MeshError, MeshResult};

pub fn list_resources() -> Vec<McpResourceDef> {
    vec![
        r(
            "agentmesh://catalog",
            "50-Feature & Adapter Catalog",
            "All 50 enterprise capabilities and connected adapters",
            "application/json",
        ),
        r(
            "agentmesh://audit/recent",
            "Recent SHA-256 Audit Ledger",
            "Latest tamper-evident audit entries",
            "application/json",
        ),
        r(
            "agentmesh://hitl/queue",
            "HITL Approval Queue",
            "Pending Linear-style Human-in-the-Loop approvals",
            "application/json",
        ),
        r(
            "agentmesh://roi/summary",
            "Business ROI Attribution",
            "USD business value, LLM spend & hours saved",
            "application/json",
        ),
        r(
            "agentmesh://topology",
            "A2A Agent Card & Topology",
            "A2A v1.0 supervisor capabilities and fleet graph",
            "application/json",
        ),
        r(
            "agentmesh://workflows",
            "Durable Workflow Runs",
            "Checkpointed DAG workflow executions",
            "application/json",
        ),
    ]
}

pub fn read_resource(
    uri: &str,
    tenant: &TenantContext,
    ctrl: &ControlToolsContext,
    data: &DataToolsContext,
) -> MeshResult<Value> {
    let payload = match uri {
        "agentmesh://catalog" => json!({
            "features_count": ctrl.registry.list().len(),
            "enabled_count": ctrl.registry.enabled_count(),
            "adapters": data.crm.search("").len() + data.erp.list_orders().len(),
            "features": ctrl.registry.list(),
        }),
        "agentmesh://audit/recent" => {
            let (valid, count) = ctrl.audit.verify_chain();
            json!({
                "chain_valid": valid,
                "total_entries": count,
                "events": ctrl.audit.recent(&tenant.tenant_id, 25)
            })
        }
        "agentmesh://hitl/queue" => json!({ "items": ctrl.hitl.list() }),
        "agentmesh://roi/summary" => {
            serde_json::to_value(ctrl.roi.summary(&tenant.tenant_id)).unwrap_or(Value::Null)
        }
        "agentmesh://topology" => {
            serde_json::to_value(default_agent_card("http://127.0.0.1:8090")).unwrap_or(Value::Null)
        }
        "agentmesh://workflows" => json!({ "runs": ctrl.workflows.list() }),
        _ => {
            return Err(MeshError::NotFound(format!(
                "MCP resource '{uri}' not found"
            )))
        }
    };

    Ok(json!({
        "contents": [{
            "uri": uri,
            "mimeType": "application/json",
            "text": serde_json::to_string_pretty(&payload).unwrap_or_default()
        }]
    }))
}

pub fn list_prompts() -> Vec<McpPromptDef> {
    vec![
        p(
            "triage_sla_breach",
            "Triage a delayed ERP order & draft SLA credit HITL proposal",
            vec![arg("order_id", "Target ERP order ID e.g. ORD-1001", true)],
        ),
        p(
            "qualify_enterprise_upsell",
            "Analyze CRM health & ARR to pitch Enterprise AI Fabric",
            vec![arg(
                "company",
                "Customer company name e.g. Nova Retail Group",
                true,
            )],
        ),
        p(
            "executive_churn_save",
            "Run multi-agent retention investigation for at-risk account",
            vec![arg("account_id", "CRM account ID e.g. ACC-903", true)],
        ),
        p(
            "audit_compliance_review",
            "Verify audit SHA-256 chain & summarize PII redactions",
            vec![],
        ),
        p(
            "chatbot_steer_workflow",
            "Inspect paused workflow checkpoints and inject steering override",
            vec![arg("run_id", "Workflow run ID", true)],
        ),
        p(
            "research_policy_brief",
            "Query ACL-isolated Hybrid RAG for SLA & security citations",
            vec![arg("topic", "Policy question or topic", true)],
        ),
    ]
}

pub fn get_prompt(name: &str, args: &Value) -> MeshResult<Value> {
    let text = match name {
        "triage_sla_breach" => {
            let oid = args["order_id"].as_str().unwrap_or("ORD-1001");
            format!("Use `erp_lookup_order` for `{oid}`, query `rag_hybrid_search` for SLA credit rules, and review `hitl_list_queue` before approving.")
        }
        "qualify_enterprise_upsell" => {
            let co = args["company"].as_str().unwrap_or("Nova Retail Group");
            format!("Call `crm_search_accounts` for `{co}`, run `a2a_dispatch` for upsell ROI projection, and verify expansion readiness.")
        }
        "executive_churn_save" => {
            let acc = args["account_id"].as_str().unwrap_or("ACC-903");
            format!("Lookup `{acc}` via `crm_lookup_account`, inspect orders with `erp_list_orders`, and start `workflow_start` retention playbook.")
        }
        "audit_compliance_review" => {
            "Call `audit_verify_chain` and read `agentmesh://audit/recent` to confirm zero tampering and verify PII redactions.".into()
        }
        "chatbot_steer_workflow" => {
            let rid = args["run_id"].as_str().unwrap_or("wf_demo");
            format!("Inspect `{rid}` via `workflow_list` then call `workflow_steer_resume` with operator instructions.")
        }
        "research_policy_brief" => {
            let topic = args["topic"].as_str().unwrap_or("SLA credit policy");
            format!("Run `rag_hybrid_search` for `{topic}` and cite exact `doc_id` and `source_uri` values.")
        }
        _ => return Err(MeshError::NotFound(format!("MCP prompt '{name}' not found"))),
    };

    Ok(json!({
        "description": format!("Enterprise prompt '{name}'"),
        "messages": [{
            "role": "user",
            "content": { "type": "text", "text": text }
        }]
    }))
}

fn r(uri: &str, name: &str, desc: &str, mime: &str) -> McpResourceDef {
    McpResourceDef {
        uri: uri.into(),
        name: name.into(),
        description: desc.into(),
        mime_type: mime.into(),
    }
}

fn arg(name: &str, desc: &str, required: bool) -> McpPromptArg {
    McpPromptArg {
        name: name.into(),
        description: desc.into(),
        required,
    }
}

fn p(name: &str, desc: &str, arguments: Vec<McpPromptArg>) -> McpPromptDef {
    McpPromptDef {
        name: name.into(),
        description: desc.into(),
        arguments,
    }
}
