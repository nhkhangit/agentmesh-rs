//! Feature #35: 5 Specialist Enterprise Agents backed by Pluggable Adapters.

use std::sync::Arc;
use std::time::Instant;

use crate::a2a::models::DelegationHop;
use crate::adapters::crm::CrmAdapter;
use crate::adapters::erp::ErpAdapter;
use crate::adapters::helpdesk::HelpdeskAdapter;
use crate::adapters::rag::HybridRagAdapter;
use crate::adapters::roi::RoiAnalyticsAdapter;
use crate::governance::audit::AuditLedger;
use crate::kernel::tenant::TenantContext;

#[derive(Debug, Clone)]
pub struct SpecialistFleet {
    pub crm: Arc<CrmAdapter>,
    pub erp: Arc<ErpAdapter>,
    pub rag: Arc<HybridRagAdapter>,
    pub helpdesk: Arc<HelpdeskAdapter>,
    pub roi: Arc<RoiAnalyticsAdapter>,
    pub audit: Arc<AuditLedger>,
}

#[derive(Debug, Clone)]
pub struct AgentOutput {
    pub hop: DelegationHop,
    pub answer_section: String,
    pub estimated_value_usd: f64,
    pub hours_saved: f64,
}

impl SpecialistFleet {
    pub fn run_customer_care(&self, tenant: &TenantContext, prompt: &str) -> AgentOutput {
        let t0 = Instant::now();
        let order_id = extract_order_id(prompt).unwrap_or("ORD-1001");
        let answer_section = match self.erp.lookup_order(order_id) {
            Ok(ord) => {
                let sla_note = if ord.sla_breached {
                    "SLA breached (>12h) — proactive 10% credit ($1,250) recommended via HITL gate"
                } else {
                    "On track within SLA"
                };
                let tck = self.helpdesk.list().into_iter().next();
                let tck_id = tck.map(|t| t.ticket_id).unwrap_or_else(|| "TCK-401".into());
                format!(
                    "**CustomerCareAgent (`{}`):** Order `{}` (`{}` · ${:.0}) is `{}` ({sla_note}). Linked ticket `{tck_id}`.",
                    ord.account_id, ord.order_id, ord.sku, ord.amount_usd, ord.status
                )
            }
            Err(_) => {
                "**CustomerCareAgent:** No specific order ID found; ready for CRM/ERP lookup."
                    .into()
            }
        };
        let latency_ms = t0.elapsed().as_millis().max(1) as u64;
        self.roi.record(
            &tenant.tenant_id,
            "CustomerCareAgent",
            180.0,
            0.002,
            1.2,
            "customer_care",
        );
        self.audit.record(
            &tenant.tenant_id,
            "CustomerCareAgent",
            "support_agent",
            "a2a.skill",
            "erp+helpdesk",
            "ok",
            0,
            latency_ms,
        );
        AgentOutput {
            hop: DelegationHop {
                from_agent: "SupervisorOrchestrator".into(),
                to_agent: "CustomerCareAgent".into(),
                skill_id: "customer-care".into(),
                mcp_tools_used: vec!["erp.lookup_order".into(), "helpdesk.list".into()],
                latency_ms,
                summary: format!("Checked order {order_id} and linked support SLA"),
            },
            answer_section,
            estimated_value_usd: 180.0,
            hours_saved: 1.2,
        }
    }

    pub fn run_deep_research(&self, tenant: &TenantContext, prompt: &str) -> AgentOutput {
        let t0 = Instant::now();
        let hits = self
            .rag
            .query(&tenant.tenant_id, "research_analyst", prompt, 2);
        let citations: Vec<String> = hits
            .iter()
            .map(|h| format!("`{}` ({} · rrf={:.3})", h.doc_id, h.source_uri, h.rrf_score))
            .collect();
        let answer_section = if hits.is_empty() {
            "**DeepResearchAgent:** No matching ACL-authorized KB documents found.".into()
        } else {
            format!(
                "**DeepResearchAgent:** Policy finding: {} [Citations: {}]",
                hits[0].snippet,
                citations.join("; ")
            )
        };
        let latency_ms = t0.elapsed().as_millis().max(1) as u64;
        self.roi.record(
            &tenant.tenant_id,
            "DeepResearchAgent",
            210.0,
            0.004,
            1.5,
            "deep_research",
        );
        self.audit.record(
            &tenant.tenant_id,
            "DeepResearchAgent",
            "research_analyst",
            "a2a.skill",
            "knowledge_rag",
            "ok",
            0,
            latency_ms,
        );
        AgentOutput {
            hop: DelegationHop {
                from_agent: "SupervisorOrchestrator".into(),
                to_agent: "DeepResearchAgent".into(),
                skill_id: "deep-research".into(),
                mcp_tools_used: vec!["rag.hybrid_search".into()],
                latency_ms,
                summary: format!("Retrieved {} ACL-scoped KB citations", hits.len()),
            },
            answer_section,
            estimated_value_usd: 210.0,
            hours_saved: 1.5,
        }
    }

    pub fn run_sales_advisory(&self, tenant: &TenantContext, prompt: &str) -> AgentOutput {
        let t0 = Instant::now();
        let query = if prompt.to_ascii_lowercase().contains("apex") {
            "Apex"
        } else if prompt.to_ascii_lowercase().contains("meridian") {
            "Meridian"
        } else {
            "Nova"
        };
        let accounts = self.crm.search(query);
        let answer_section = if let Some(acc) = accounts.first() {
            format!(
                "**SalesAdvisorAgent:** `{}` (`{}` · Tier `{}`, ARR `${:.0}`, Health `{}/100`, Stage `{}`) qualifies for Enterprise AI Fabric 25-seat MCP + Voice add-on (+$54K ARR expansion).",
                acc.company_name, acc.account_id, acc.tier, acc.arr_usd, acc.health_score, acc.lifecycle_stage
            )
        } else {
            "**SalesAdvisorAgent:** Account ready for consultative qualification.".into()
        };
        let latency_ms = t0.elapsed().as_millis().max(1) as u64;
        self.roi.record(
            &tenant.tenant_id,
            "SalesAdvisorAgent",
            320.0,
            0.003,
            1.6,
            "sales_advisory",
        );
        self.audit.record(
            &tenant.tenant_id,
            "SalesAdvisorAgent",
            "sales_advisor",
            "a2a.skill",
            "crm+roi",
            "ok",
            1,
            latency_ms,
        );
        AgentOutput {
            hop: DelegationHop {
                from_agent: "SupervisorOrchestrator".into(),
                to_agent: "SalesAdvisorAgent".into(),
                skill_id: "sales-advisory".into(),
                mcp_tools_used: vec!["crm.search_accounts".into(), "roi.project".into()],
                latency_ms,
                summary: "Evaluated CRM expansion stage & projected ARR uplift".into(),
            },
            answer_section,
            estimated_value_usd: 320.0,
            hours_saved: 1.6,
        }
    }

    pub fn run_ops_compliance(&self, tenant: &TenantContext) -> AgentOutput {
        let t0 = Instant::now();
        let (valid, count) = self.audit.verify_chain();
        let roi = self.roi.summary(&tenant.tenant_id);
        let latency_ms = t0.elapsed().as_millis().max(1) as u64;
        AgentOutput {
            hop: DelegationHop {
                from_agent: "SupervisorOrchestrator".into(),
                to_agent: "OpsComplianceAgent".into(),
                skill_id: "ops-compliance".into(),
                mcp_tools_used: vec!["audit.verify_chain".into(), "roi.summary".into()],
                latency_ms,
                summary: format!("Verified SHA-256 ledger ({count} entries, valid={valid})"),
            },
            answer_section: format!(
                "**OpsComplianceAgent:** Audit chain verified (`{count}` entries, intact=`{valid}`), Cumulative Net ROI `{:.0}%` (`${:.2}` value / `{:.2}h` saved).",
                roi.net_roi_percent, roi.total_value_usd, roi.total_hours_saved
            ),
            estimated_value_usd: 60.0,
            hours_saved: 0.4,
        }
    }
}

fn extract_order_id(text: &str) -> Option<&str> {
    text.split_whitespace()
        .map(|t| t.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-'))
        .find(|t| t.starts_with("ORD-"))
}
