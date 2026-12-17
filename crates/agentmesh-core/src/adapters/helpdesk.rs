//! Feature #28: Helpdesk Ticketing & SLA Breach Escalation Adapter.

use std::collections::HashMap;

use chrono::Utc;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::adapters::sdk::{BoxFuture, EnterpriseAdapter};
use crate::kernel::tenant::TenantContext;
use crate::kernel::trace::new_id;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelpdeskTicket {
    pub ticket_id: String,
    pub account_id: String,
    pub subject: String,
    pub priority: String,
    pub status: String,
    pub assignee: String,
    pub created_at: String,
}

#[derive(Debug)]
pub struct HelpdeskAdapter {
    tickets: RwLock<HashMap<String, HelpdeskTicket>>,
}

impl Default for HelpdeskAdapter {
    fn default() -> Self {
        Self::new_seeded()
    }
}

impl HelpdeskAdapter {
    pub fn new_seeded() -> Self {
        let mut map = HashMap::new();
        map.insert(
            "TCK-401".into(),
            HelpdeskTicket {
                ticket_id: "TCK-401".into(),
                account_id: "ACC-901".into(),
                subject: "ORD-1001 customs clearance SLA delay".into(),
                priority: "P1".into(),
                status: "open".into(),
                assignee: "customer-care-agent".into(),
                created_at: Utc::now().to_rfc3339(),
            },
        );
        Self {
            tickets: RwLock::new(map),
        }
    }

    pub fn create(&self, account_id: &str, subject: &str, priority: &str) -> HelpdeskTicket {
        let id = new_id("TCK");
        let ticket = HelpdeskTicket {
            ticket_id: id.clone(),
            account_id: account_id.into(),
            subject: subject.into(),
            priority: priority.into(),
            status: "open".into(),
            assignee: "support-triage-queue".into(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.tickets.write().insert(id, ticket.clone());
        ticket
    }

    pub fn escalate(&self, ticket_id: &str, assignee: &str) -> MeshResult<HelpdeskTicket> {
        let mut guard = self.tickets.write();
        let t = guard
            .get_mut(ticket_id)
            .ok_or_else(|| MeshError::NotFound(format!("ticket '{ticket_id}' not found")))?;
        t.priority = "P0".into();
        t.status = "escalated".into();
        t.assignee = assignee.into();
        Ok(t.clone())
    }

    pub fn list(&self) -> Vec<HelpdeskTicket> {
        let mut out: Vec<HelpdeskTicket> = self.tickets.read().values().cloned().collect();
        out.sort_by(|a, b| a.ticket_id.cmp(&b.ticket_id));
        out
    }
}

impl EnterpriseAdapter for HelpdeskAdapter {
    fn id(&self) -> &str {
        "helpdesk"
    }

    fn description(&self) -> &str {
        "Enterprise Helpdesk ticketing, P0 SLA escalation & human queue routing"
    }

    fn actions(&self) -> Vec<String> {
        vec!["create".into(), "escalate".into(), "list".into()]
    }

    fn invoke<'a>(
        &'a self,
        _tenant: &'a TenantContext,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>> {
        Box::pin(async move {
            match action {
                "create" => {
                    let acc = params["account_id"].as_str().unwrap_or("ACC-901");
                    let subj = params["subject"]
                        .as_str()
                        .ok_or_else(|| MeshError::Validation("missing subject".into()))?;
                    let prio = params["priority"].as_str().unwrap_or("P1");
                    Ok(serde_json::to_value(self.create(acc, subj, prio)).unwrap_or(Value::Null))
                }
                "escalate" => {
                    let tid = params["ticket_id"]
                        .as_str()
                        .ok_or_else(|| MeshError::Validation("missing ticket_id".into()))?;
                    let assignee = params["assignee"].as_str().unwrap_or("oncall-lead");
                    Ok(serde_json::to_value(self.escalate(tid, assignee)?).unwrap_or(Value::Null))
                }
                "list" => Ok(json!({ "tickets": self.list() })),
                _ => Err(MeshError::Validation(format!(
                    "unsupported helpdesk action '{action}'"
                ))),
            }
        })
    }
}
