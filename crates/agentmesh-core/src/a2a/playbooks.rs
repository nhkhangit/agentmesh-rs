//! Feature #42: Autonomous Event & Cron Playbooks Engine.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybookRule {
    pub id: String,
    pub trigger_event: String,
    pub condition: String,
    pub target_workflow: String,
    pub auto_submit_hitl: bool,
}

#[derive(Debug, Clone)]
pub struct PlaybookEngine {
    rules: Vec<PlaybookRule>,
}

impl Default for PlaybookEngine {
    fn default() -> Self {
        Self::new_seeded()
    }
}

impl PlaybookEngine {
    pub fn new_seeded() -> Self {
        Self {
            rules: vec![
                PlaybookRule {
                    id: "PB-SLA-BREACH".into(),
                    trigger_event: "erp.sla_breached".into(),
                    condition: "eta_hours > 12".into(),
                    target_workflow: "sla-credit-mitigation".into(),
                    auto_submit_hitl: true,
                },
                PlaybookRule {
                    id: "PB-CHURN-SAVE".into(),
                    trigger_event: "crm.health_drop".into(),
                    condition: "health_score < 60".into(),
                    target_workflow: "executive-churn-save".into(),
                    auto_submit_hitl: true,
                },
                PlaybookRule {
                    id: "PB-VIP-UPSELL".into(),
                    trigger_event: "crm.expansion_ready".into(),
                    condition: "arr_usd >= 100000".into(),
                    target_workflow: "enterprise-upsell-proposal".into(),
                    auto_submit_hitl: false,
                },
            ],
        }
    }

    pub fn match_event(&self, event_topic: &str) -> Vec<PlaybookRule> {
        self.rules
            .iter()
            .filter(|r| r.trigger_event == event_topic)
            .cloned()
            .collect()
    }

    pub fn list(&self) -> &[PlaybookRule] {
        &self.rules
    }
}
