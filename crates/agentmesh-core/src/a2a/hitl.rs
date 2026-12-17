//! Feature #38: Linear-Style Human-in-the-Loop (HITL) Triage & Approval Queue.

use std::collections::HashMap;

use chrono::Utc;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::kernel::trace::new_id;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriageState {
    NeedsApproval,
    Approved,
    Rejected,
    Steered,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HitlTriageItem {
    pub item_id: String,
    pub tenant_id: String,
    pub title: String,
    pub requested_by_agent: String,
    pub target_adapter: String,
    pub priority: String,
    pub state: TriageState,
    pub diff_preview: Value,
    pub reviewer_note: Option<String>,
    pub updated_at: String,
}

#[derive(Debug)]
pub struct HitlQueue {
    items: RwLock<HashMap<String, HitlTriageItem>>,
}

impl Default for HitlQueue {
    fn default() -> Self {
        Self::new_seeded()
    }
}

impl HitlQueue {
    pub fn new_seeded() -> Self {
        let mut map = HashMap::new();
        map.insert(
            "HITL-101".into(),
            HitlTriageItem {
                item_id: "HITL-101".into(),
                tenant_id: "acme-enterprise".into(),
                title: "Issue 10% SLA Credit ($1,250) on ORD-1001 for Nova Retail Group".into(),
                requested_by_agent: "CustomerCareAgent".into(),
                target_adapter: "erp.issue_credit".into(),
                priority: "P1".into(),
                state: TriageState::NeedsApproval,
                diff_preview: json!({
                    "order_id": "ORD-1001",
                    "status": { "before": "delayed_customs", "after": "credit_issued_$1250" },
                    "credit_usd": 1250.0
                }),
                reviewer_note: None,
                updated_at: Utc::now().to_rfc3339(),
            },
        );
        map.insert(
            "HITL-102".into(),
            HitlTriageItem {
                item_id: "HITL-102".into(),
                tenant_id: "acme-enterprise".into(),
                title: "Propose 25-Seat Enterprise AI Add-On (+$54K ARR) to Meridian Logistics"
                    .into(),
                requested_by_agent: "SalesAdvisorAgent".into(),
                target_adapter: "crm.upsert".into(),
                priority: "P2".into(),
                state: TriageState::NeedsApproval,
                diff_preview: json!({
                    "account_id": "ACC-903",
                    "lifecycle_stage": { "before": "churn_risk", "after": "executive_save_offer" }
                }),
                reviewer_note: None,
                updated_at: Utc::now().to_rfc3339(),
            },
        );
        Self {
            items: RwLock::new(map),
        }
    }

    pub fn submit(
        &self,
        tenant_id: &str,
        title: &str,
        agent: &str,
        adapter: &str,
        priority: &str,
        diff_preview: Value,
    ) -> HitlTriageItem {
        let id = new_id("HITL");
        let item = HitlTriageItem {
            item_id: id.clone(),
            tenant_id: tenant_id.into(),
            title: title.into(),
            requested_by_agent: agent.into(),
            target_adapter: adapter.into(),
            priority: priority.into(),
            state: TriageState::NeedsApproval,
            diff_preview,
            reviewer_note: None,
            updated_at: Utc::now().to_rfc3339(),
        };
        self.items.write().insert(id, item.clone());
        item
    }

    pub fn decide(
        &self,
        item_id: &str,
        state: TriageState,
        note: Option<&str>,
    ) -> MeshResult<HitlTriageItem> {
        let mut guard = self.items.write();
        let item = guard
            .get_mut(item_id)
            .ok_or_else(|| MeshError::NotFound(format!("HITL item '{item_id}' not found")))?;
        item.state = state;
        item.reviewer_note = note.map(ToString::to_string);
        item.updated_at = Utc::now().to_rfc3339();
        Ok(item.clone())
    }

    pub fn list(&self) -> Vec<HitlTriageItem> {
        let mut out: Vec<HitlTriageItem> = self.items.read().values().cloned().collect();
        out.sort_by(|a, b| a.item_id.cmp(&b.item_id));
        out
    }
}
