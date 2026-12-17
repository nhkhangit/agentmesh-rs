//! Feature #29: Business ROI & Revenue Attribution Engine.

use std::collections::HashMap;

use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::adapters::sdk::{BoxFuture, EnterpriseAdapter};
use crate::kernel::tenant::TenantContext;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoiEvent {
    pub tenant_id: String,
    pub agent_id: String,
    pub value_usd: f64,
    pub llm_cost_usd: f64,
    pub hours_saved: f64,
    pub category: String,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoiSummary {
    pub tenant_id: String,
    pub events_count: usize,
    pub total_value_usd: f64,
    pub total_llm_cost_usd: f64,
    pub total_hours_saved: f64,
    pub net_roi_percent: f64,
    pub by_agent: HashMap<String, f64>,
}

#[derive(Debug, Default)]
pub struct RoiAnalyticsAdapter {
    events: Mutex<Vec<RoiEvent>>,
}

impl RoiAnalyticsAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(
        &self,
        tenant_id: &str,
        agent_id: &str,
        value_usd: f64,
        llm_cost_usd: f64,
        hours_saved: f64,
        category: &str,
    ) {
        self.events.lock().push(RoiEvent {
            tenant_id: tenant_id.into(),
            agent_id: agent_id.into(),
            value_usd,
            llm_cost_usd,
            hours_saved,
            category: category.into(),
            timestamp: Utc::now().to_rfc3339(),
        });
    }

    pub fn summary(&self, tenant_id: &str) -> RoiSummary {
        let guard = self.events.lock();
        let mut count = 0_usize;
        let mut val = 0.0_f64;
        let mut cost = 0.0_f64;
        let mut hrs = 0.0_f64;
        let mut by_agent: HashMap<String, f64> = HashMap::new();

        for ev in guard.iter().filter(|e| e.tenant_id == tenant_id) {
            count += 1;
            val += ev.value_usd;
            cost += ev.llm_cost_usd;
            hrs += ev.hours_saved;
            *by_agent.entry(ev.agent_id.clone()).or_default() += ev.value_usd;
        }
        let net_roi_percent = if cost > 0.0 {
            ((val - cost) / cost) * 100.0
        } else if val > 0.0 {
            9_900.0
        } else {
            0.0
        };
        RoiSummary {
            tenant_id: tenant_id.into(),
            events_count: count,
            total_value_usd: (val * 100.0).round() / 100.0,
            total_llm_cost_usd: (cost * 10_000.0).round() / 10_000.0,
            total_hours_saved: (hrs * 100.0).round() / 100.0,
            net_roi_percent: (net_roi_percent * 10.0).round() / 10.0,
            by_agent,
        }
    }
}

impl EnterpriseAdapter for RoiAnalyticsAdapter {
    fn id(&self) -> &str {
        "roi_analytics"
    }

    fn description(&self) -> &str {
        "Business value USD, hours saved, LLM spend & net ROI attribution tracker"
    }

    fn actions(&self) -> Vec<String> {
        vec!["summary".into(), "record".into()]
    }

    fn invoke<'a>(
        &'a self,
        tenant: &'a TenantContext,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>> {
        Box::pin(async move {
            match action {
                "summary" => Ok(
                    serde_json::to_value(self.summary(&tenant.tenant_id)).unwrap_or(Value::Null)
                ),
                "record" => {
                    let agent = params["agent_id"].as_str().unwrap_or("supervisor");
                    let val = params["value_usd"].as_f64().unwrap_or(100.0);
                    let cost = params["llm_cost_usd"].as_f64().unwrap_or(0.02);
                    let hrs = params["hours_saved"].as_f64().unwrap_or(0.5);
                    let cat = params["category"].as_str().unwrap_or("automation");
                    self.record(&tenant.tenant_id, agent, val, cost, hrs, cat);
                    Ok(json!({ "recorded": true, "summary": self.summary(&tenant.tenant_id) }))
                }
                _ => Err(MeshError::Validation(format!(
                    "unsupported ROI action '{action}'"
                ))),
            }
        })
    }
}
