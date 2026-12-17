//! Feature #36: Multi-Agent Delegation Router, Cycle Guard & Fan-Out Aggregator.

use std::collections::HashSet;
use std::sync::Arc;

use chrono::Utc;
use serde_json::json;

use crate::a2a::agents::{AgentOutput, SpecialistFleet};
use crate::a2a::models::{A2AMessage, AgentTask, Artifact, MessagePart, TaskState};
use crate::a2a::store::A2ATaskStore;
use crate::governance::finops::FinOpsLedger;
use crate::governance::firewall::PromptFirewall;
use crate::governance::pii::redact_pii_and_secrets;
use crate::kernel::event_bus::EventBus;
use crate::kernel::tenant::TenantContext;
use crate::kernel::trace::{new_id, TraceContext};
use crate::MeshResult;

#[derive(Debug, Clone)]
pub struct DelegationRouter {
    pub fleet: SpecialistFleet,
    pub store: Arc<A2ATaskStore>,
    pub firewall: PromptFirewall,
    pub finops: Arc<FinOpsLedger>,
    pub events: Arc<EventBus>,
    pub max_hops: usize,
}

impl DelegationRouter {
    pub fn dispatch(
        &self,
        tenant: &TenantContext,
        user_prompt: &str,
        message_id: Option<&str>,
        context_id: Option<&str>,
    ) -> MeshResult<AgentTask> {
        if let Some(mid) = message_id {
            if let Some(existing) = self.store.lookup_idempotent(&tenant.tenant_id, mid) {
                return Ok(existing);
            }
        }

        let fw = self.firewall.inspect(user_prompt)?;
        let red = redact_pii_and_secrets(&fw.sanitized_prompt);
        let trace = TraceContext::new_root();

        self.finops.record_usage(
            &tenant.tenant_id,
            tenant.quotas.monthly_budget_usd,
            "gpt-4o-mini",
            (red.sanitized.len() as u64 / 4).max(32),
            180,
        )?;

        let skills = select_skills(&red.sanitized, self.max_hops);
        let mut visited: HashSet<&str> = HashSet::new();
        let mut outputs: Vec<AgentOutput> = Vec::new();

        for skill in skills {
            if outputs.len() >= self.max_hops || !visited.insert(skill) {
                continue;
            }
            let out = match skill {
                "customer-care" => self.fleet.run_customer_care(tenant, &red.sanitized),
                "deep-research" => self.fleet.run_deep_research(tenant, &red.sanitized),
                "sales-advisory" => self.fleet.run_sales_advisory(tenant, &red.sanitized),
                _ => self.fleet.run_ops_compliance(tenant),
            };
            outputs.push(out);
        }

        let mut sections: Vec<String> = Vec::with_capacity(outputs.len() + 1);
        let mut hops = Vec::with_capacity(outputs.len());
        let mut total_val = 0.0_f64;
        let mut total_hrs = 0.0_f64;

        for out in outputs {
            total_val += out.estimated_value_usd;
            total_hrs += out.hours_saved;
            sections.push(out.answer_section);
            hops.push(out.hop);
        }

        let summary_reply = format!(
            "{}\n\n_Orchestrated `{}` specialist hops · Estimated value `${:.0}` ({:.1}h saved) · PII masked `{}`_",
            sections.join("\n\n"),
            hops.len(),
            total_val,
            total_hrs,
            red.redactions
        );

        let task = AgentTask {
            id: new_id("task"),
            context_id: context_id
                .map(ToString::to_string)
                .unwrap_or_else(|| new_id("ctx")),
            tenant_id: tenant.tenant_id.clone(),
            state: TaskState::Completed,
            history: vec![
                A2AMessage {
                    message_id: message_id.map(ToString::to_string),
                    role: "ROLE_USER".into(),
                    parts: vec![MessagePart {
                        text: Some(red.sanitized),
                        data: None,
                    }],
                },
                A2AMessage {
                    message_id: Some(new_id("msg")),
                    role: "ROLE_AGENT".into(),
                    parts: vec![MessagePart {
                        text: Some(summary_reply.clone()),
                        data: None,
                    }],
                },
            ],
            artifacts: vec![Artifact {
                artifact_id: new_id("art"),
                name: "delegation-synthesis".into(),
                parts: vec![MessagePart {
                    text: Some(summary_reply),
                    data: Some(json!({ "delegationTrace": hops })),
                }],
            }],
            metadata: json!({
                "traceparent": trace.to_traceparent(),
                "delegationTrace": hops,
                "piiRedactions": red.redactions,
                "estimatedValueUsd": total_val,
                "hoursSaved": total_hrs
            }),
            updated_at: Utc::now().to_rfc3339(),
        };

        self.store.save(task.clone(), message_id);
        self.events.publish(
            new_id("ev"),
            "a2a.task.completed",
            &tenant.tenant_id,
            json!({
                "task_id": task.id,
                "hops": task.metadata["delegationTrace"].as_array().map(|a| a.len()).unwrap_or(0),
                "traceparent": task.metadata["traceparent"],
            }),
        );
        Ok(task)
    }
}

fn select_skills(prompt: &str, max_hops: usize) -> Vec<&'static str> {
    let lower = prompt.to_ascii_lowercase();
    let mut chosen = Vec::new();
    if lower.contains("ord-")
        || lower.contains("order")
        || lower.contains("sla")
        || lower.contains("ticket")
    {
        chosen.push("customer-care");
    }
    if lower.contains("policy")
        || lower.contains("research")
        || lower.contains("sla")
        || lower.contains("compliance")
        || lower.contains("rag")
    {
        chosen.push("deep-research");
    }
    if lower.contains("nova")
        || lower.contains("apex")
        || lower.contains("meridian")
        || lower.contains("upgrade")
        || lower.contains("upsell")
        || lower.contains("sales")
    {
        chosen.push("sales-advisory");
    }
    if lower.contains("audit") || lower.contains("roi") || lower.contains("compliance") {
        chosen.push("ops-compliance");
    }
    if chosen.is_empty() {
        chosen.push("customer-care");
        chosen.push("deep-research");
        chosen.push("sales-advisory");
    }
    chosen.truncate(max_hops.max(1));
    chosen
}
