//! Feature #47: 12 Enterprise Data MCP Tools (CRM, ERP, RAG, SQL, Helpdesk, Notifier).

use std::sync::Arc;

use serde_json::{json, Value};

use crate::adapters::{
    chunker::index_markdown_into_rag,
    crm::{CrmAccount, CrmAdapter},
    erp::ErpAdapter,
    helpdesk::HelpdeskAdapter,
    notifier::NotifierAdapter,
    rag::HybridRagAdapter,
    sql_sandbox::SqlSandboxAdapter,
};
use crate::kernel::tenant::TenantContext;
use crate::mcp::protocol::McpToolDef;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone)]
pub struct DataToolsContext {
    pub crm: Arc<CrmAdapter>,
    pub erp: Arc<ErpAdapter>,
    pub rag: Arc<HybridRagAdapter>,
    pub sql: Arc<SqlSandboxAdapter>,
    pub helpdesk: Arc<HelpdeskAdapter>,
    pub notifier: Arc<NotifierAdapter>,
}

pub fn data_tool_definitions() -> Vec<McpToolDef> {
    vec![
        t(
            "crm_lookup_account",
            "Lookup CRM Customer 360 account with PII-redacted contact",
            "crm:read",
            json!({"type":"object","properties":{"account_id":{"type":"string"}},"required":["account_id"]}),
        ),
        t(
            "crm_search_accounts",
            "Search CRM enterprise accounts by keyword or tier",
            "crm:read",
            json!({"type":"object","properties":{"query":{"type":"string"}}}),
        ),
        t(
            "crm_upsert_account",
            "Create or update a CRM enterprise account record",
            "crm:write",
            json!({"type":"object","properties":{"account_id":{"type":"string"},"company_name":{"type":"string"},"tier":{"type":"string"},"arr_usd":{"type":"number"},"health_score":{"type":"integer"},"lifecycle_stage":{"type":"string"},"primary_contact_email":{"type":"string"},"region":{"type":"string"}},"required":["account_id","company_name"]}),
        ),
        t(
            "erp_lookup_order",
            "Lookup ERP order fulfillment status, amount, ETA & SLA breach flag",
            "erp:read",
            json!({"type":"object","properties":{"order_id":{"type":"string"}},"required":["order_id"]}),
        ),
        t(
            "erp_list_orders",
            "List all active enterprise ERP orders",
            "erp:read",
            json!({"type":"object","properties":{}}),
        ),
        t(
            "erp_reserve_inventory",
            "Reserve SKU inventory stock inside ERP",
            "erp:write",
            json!({"type":"object","properties":{"sku":{"type":"string"},"qty":{"type":"integer"}},"required":["sku","qty"]}),
        ),
        t(
            "rag_hybrid_search",
            "Query ACL-isolated Hybrid Knowledge RAG (BM25 + dense cosine RRF)",
            "rag:read",
            json!({"type":"object","properties":{"query":{"type":"string"},"role":{"type":"string"},"top_k":{"type":"integer"}},"required":["query"]}),
        ),
        t(
            "rag_ingest_markdown",
            "Chunk and index Markdown policy or runbook into Knowledge RAG",
            "rag:write",
            json!({"type":"object","properties":{"doc_prefix":{"type":"string"},"source_uri":{"type":"string"},"markdown":{"type":"string"}},"required":["doc_prefix","markdown"]}),
        ),
        t(
            "sql_readonly_query",
            "Execute safe read-only analytical SELECT query on CRM/ERP tables",
            "sql:read",
            json!({"type":"object","properties":{"sql":{"type":"string"},"limit":{"type":"integer"}},"required":["sql"]}),
        ),
        t(
            "helpdesk_create_ticket",
            "Create an enterprise Helpdesk support ticket",
            "helpdesk:write",
            json!({"type":"object","properties":{"account_id":{"type":"string"},"subject":{"type":"string"},"priority":{"type":"string"}},"required":["subject"]}),
        ),
        t(
            "helpdesk_escalate_ticket",
            "Escalate Helpdesk ticket to P0 and assign on-call lead",
            "helpdesk:write",
            json!({"type":"object","properties":{"ticket_id":{"type":"string"},"assignee":{"type":"string"}},"required":["ticket_id"]}),
        ),
        t(
            "notifier_dispatch_webhook",
            "Dispatch HMAC-SHA256 signed notification to Slack/Teams/Webhook",
            "notify:write",
            json!({"type":"object","properties":{"channel":{"type":"string"},"destination":{"type":"string"},"summary":{"type":"string"}},"required":["summary"]}),
        ),
    ]
}

pub fn execute_data_tool(
    ctx: &DataToolsContext,
    tenant: &TenantContext,
    name: &str,
    args: &Value,
) -> Option<MeshResult<Value>> {
    let res = match name {
        "crm_lookup_account" => {
            let id = args["account_id"].as_str().unwrap_or("");
            ctx.crm
                .get_redacted(id)
                .map(|a| serde_json::to_value(a).unwrap_or(Value::Null))
        }
        "crm_search_accounts" => {
            let q = args["query"].as_str().unwrap_or("");
            let list = ctx.crm.search(q);
            Ok(json!({ "accounts": list, "count": list.len() }))
        }
        "crm_upsert_account" => {
            let acc = CrmAccount {
                account_id: args["account_id"].as_str().unwrap_or("ACC-NEW").into(),
                company_name: args["company_name"]
                    .as_str()
                    .unwrap_or("Unnamed Corp")
                    .into(),
                tier: args["tier"].as_str().unwrap_or("Growth").into(),
                arr_usd: args["arr_usd"].as_f64().unwrap_or(25_000.0),
                health_score: args["health_score"].as_u64().unwrap_or(80) as u8,
                lifecycle_stage: args["lifecycle_stage"]
                    .as_str()
                    .unwrap_or("onboarding")
                    .into(),
                primary_contact_email: args["primary_contact_email"]
                    .as_str()
                    .unwrap_or("ops@example.com")
                    .into(),
                region: args["region"].as_str().unwrap_or(&tenant.region).into(),
            };
            Ok(serde_json::to_value(ctx.crm.upsert(acc)).unwrap_or(Value::Null))
        }
        "erp_lookup_order" => {
            let id = args["order_id"].as_str().unwrap_or("");
            ctx.erp
                .lookup_order(id)
                .map(|o| serde_json::to_value(o).unwrap_or(Value::Null))
        }
        "erp_list_orders" => Ok(json!({ "orders": ctx.erp.list_orders() })),
        "erp_reserve_inventory" => {
            let sku = args["sku"].as_str().unwrap_or("");
            let qty = args["qty"].as_u64().unwrap_or(1) as u32;
            ctx.erp
                .reserve_inventory(sku, qty)
                .map(|rem| json!({ "sku": sku, "remaining": rem }))
        }
        "rag_hybrid_search" => {
            let q = args["query"].as_str().unwrap_or("");
            let role = args["role"].as_str().unwrap_or("research_analyst");
            let top_k = args["top_k"].as_u64().unwrap_or(3) as usize;
            let hits = ctx.rag.query(&tenant.tenant_id, role, q, top_k);
            Ok(json!({ "hits": hits, "count": hits.len() }))
        }
        "rag_ingest_markdown" => {
            let prefix = args["doc_prefix"].as_str().unwrap_or("DOC-MCP");
            let uri = args["source_uri"]
                .as_str()
                .unwrap_or("kb://mcp-ingested.md");
            let md = args["markdown"].as_str().unwrap_or("");
            if md.trim().is_empty() {
                Err(MeshError::Validation("markdown cannot be empty".into()))
            } else {
                let n = index_markdown_into_rag(
                    &ctx.rag,
                    prefix,
                    &tenant.tenant_id,
                    vec!["support_agent".into(), "research_analyst".into()],
                    uri,
                    md,
                );
                Ok(json!({ "chunks_indexed": n, "source_uri": uri }))
            }
        }
        "sql_readonly_query" => {
            let sql = args["sql"].as_str().unwrap_or("");
            let limit = args["limit"].as_u64().unwrap_or(20) as usize;
            ctx.sql.execute(sql, limit)
        }
        "helpdesk_create_ticket" => {
            let acc = args["account_id"].as_str().unwrap_or("ACC-901");
            let subj = args["subject"]
                .as_str()
                .unwrap_or("Customer support escalation");
            let prio = args["priority"].as_str().unwrap_or("P1");
            Ok(serde_json::to_value(ctx.helpdesk.create(acc, subj, prio)).unwrap_or(Value::Null))
        }
        "helpdesk_escalate_ticket" => {
            let tid = args["ticket_id"].as_str().unwrap_or("");
            let assignee = args["assignee"].as_str().unwrap_or("oncall-sre");
            ctx.helpdesk
                .escalate(tid, assignee)
                .map(|t| serde_json::to_value(t).unwrap_or(Value::Null))
        }
        "notifier_dispatch_webhook" => {
            let ch = args["channel"].as_str().unwrap_or("slack");
            let dst = args["destination"].as_str().unwrap_or("#ops-alerts");
            let msg = args["summary"].as_str().unwrap_or("AgentMesh alert");
            ctx.notifier
                .dispatch(ch, dst, msg)
                .map(|d| serde_json::to_value(d).unwrap_or(Value::Null))
        }
        _ => return None,
    };
    Some(res)
}

fn t(name: &str, desc: &str, scope: &str, schema: Value) -> McpToolDef {
    McpToolDef {
        name: name.into(),
        description: desc.into(),
        input_schema: schema,
        required_scope: scope.into(),
    }
}
