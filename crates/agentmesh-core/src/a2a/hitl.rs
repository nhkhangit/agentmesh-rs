//! Feature #38: Linear-Style Human-in-the-Loop (HITL) Triage & Approval Queue.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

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
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub recipient_id: String,
    #[serde(default)]
    pub action_result: Option<String>,
}

#[derive(Debug)]
pub struct HitlQueue {
    data_path: Option<PathBuf>,
    items: RwLock<HashMap<String, HitlTriageItem>>,
}

impl Default for HitlQueue {
    fn default() -> Self {
        Self::new_seeded()
    }
}

impl HitlQueue {
    pub fn new_empty() -> Self {
        Self {
            data_path: None,
            items: RwLock::new(HashMap::new()),
        }
    }

    pub fn open(data_dir: Option<&str>, seeded: bool) -> Self {
        let path = data_dir.map(|d| PathBuf::from(d).join("hitl.json"));
        let mut map = HashMap::new();
        let mut loaded_from_disk = false;
        if let Some(ref p) = path {
            if let Ok(raw) = fs::read_to_string(p) {
                if let Ok(list) = serde_json::from_str::<Vec<HitlTriageItem>>(&raw) {
                    loaded_from_disk = true;
                    for item in list {
                        map.insert(item.item_id.clone(), item);
                    }
                }
            }
        }
        if !loaded_from_disk && seeded {
            map = Self::seeded_map();
        }
        Self {
            data_path: path,
            items: RwLock::new(map),
        }
    }

    fn persist(&self, map: &HashMap<String, HitlTriageItem>) -> std::io::Result<()> {
        if let Some(ref p) = self.data_path {
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent)?;
            }
            let list: Vec<&HitlTriageItem> = map.values().collect();
            let tmp = p.with_extension("json.tmp");
            fs::write(&tmp, serde_json::to_vec_pretty(&list)?)?;
            fs::rename(tmp, p)?;
        }
        Ok(())
    }

    fn seeded_map() -> HashMap<String, HitlTriageItem> {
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
                channel: "demo".into(),
                recipient_id: String::new(),
                action_result: None,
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
                channel: "demo".into(),
                recipient_id: String::new(),
                action_result: None,
            },
        );
        map
    }

    pub fn new_seeded() -> Self {
        Self {
            data_path: None,
            items: RwLock::new(Self::seeded_map()),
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
        self.submit_with_context(
            tenant_id,
            title,
            agent,
            adapter,
            priority,
            diff_preview,
            "",
            "",
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_with_context(
        &self,
        tenant_id: &str,
        title: &str,
        agent: &str,
        adapter: &str,
        priority: &str,
        diff_preview: Value,
        channel: &str,
        recipient_id: &str,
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
            channel: channel.into(),
            recipient_id: recipient_id.into(),
            action_result: None,
        };
        let mut guard = self.items.write();
        guard.insert(id, item.clone());
        if let Err(error) = self.persist(&guard) {
            eprintln!("Failed to persist approval request: {error}");
        }
        item
    }

    pub fn decide(
        &self,
        item_id: &str,
        state: TriageState,
        note: Option<&str>,
    ) -> MeshResult<HitlTriageItem> {
        // Claim the pending item before the HTTP layer runs any side effect.
        self.update(item_id, |item| {
            if item.state != TriageState::NeedsApproval || state == TriageState::NeedsApproval {
                return Err(MeshError::Validation(
                    "HITL item is no longer pending or decision is invalid".into(),
                ));
            }
            item.state = state;
            item.reviewer_note = note.map(str::to_owned);
            Ok(())
        })
    }

    pub fn record_action_result(
        &self,
        item_id: &str,
        result: String,
    ) -> MeshResult<HitlTriageItem> {
        self.update(item_id, |item| {
            if item.state != TriageState::Approved || item.action_result.is_some() {
                return Err(MeshError::Validation(
                    "HITL item cannot accept a result".into(),
                ));
            }
            item.action_result = Some(result);
            Ok(())
        })
    }

    fn update(
        &self,
        item_id: &str,
        apply: impl FnOnce(&mut HitlTriageItem) -> MeshResult<()>,
    ) -> MeshResult<HitlTriageItem> {
        let mut guard = self.items.write();
        let item = guard
            .get_mut(item_id)
            .ok_or_else(|| MeshError::NotFound(format!("HITL item '{item_id}' not found")))?;
        let previous = item.clone();
        apply(item)?;
        item.updated_at = Utc::now().to_rfc3339();
        let cloned = item.clone();
        if let Err(error) = self.persist(&guard) {
            guard.insert(item_id.into(), previous);
            return Err(MeshError::Internal(format!(
                "Failed to record HITL update: {error}"
            )));
        }
        Ok(cloned)
    }

    pub fn list(&self) -> Vec<HitlTriageItem> {
        let mut out: Vec<HitlTriageItem> = self.items.read().values().cloned().collect();
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        out
    }
}
