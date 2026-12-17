//! Feature #15: FinOps Token Metering & Tenant Budget Guard.

use std::collections::HashMap;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TenantUsage {
    pub tenant_id: String,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_cost_usd: f64,
    pub budget_cap_usd: f64,
}

#[derive(Debug, Default)]
pub struct FinOpsLedger {
    usage: Mutex<HashMap<String, TenantUsage>>,
}

impl FinOpsLedger {
    pub fn new() -> Self {
        Self {
            usage: Mutex::new(HashMap::new()),
        }
    }

    pub fn model_price_per_1k(model: &str) -> (f64, f64) {
        match model {
            "gpt-4o" | "claude-3.7-sonnet" => (0.003, 0.015),
            "gpt-4o-mini" | "gemini-2.5-flash" => (0.00015, 0.0006),
            _ => (0.0001, 0.0004),
        }
    }

    pub fn record_usage(
        &self,
        tenant_id: &str,
        budget_cap_usd: f64,
        model: &str,
        prompt_tokens: u64,
        completion_tokens: u64,
    ) -> MeshResult<TenantUsage> {
        let (pin, pout) = Self::model_price_per_1k(model);
        let cost = (prompt_tokens as f64 / 1000.0) * pin
            + (completion_tokens as f64 / 1000.0) * pout;

        let mut guard = self.usage.lock();
        let entry = guard
            .entry(tenant_id.to_string())
            .or_insert_with(|| TenantUsage {
                tenant_id: tenant_id.to_string(),
                prompt_tokens: 0,
                completion_tokens: 0,
                total_cost_usd: 0.0,
                budget_cap_usd,
            });
        entry.budget_cap_usd = budget_cap_usd;
        if entry.total_cost_usd + cost > entry.budget_cap_usd {
            return Err(MeshError::BudgetExceeded(format!(
                "tenant '{tenant_id}' exceeded budget cap ${:.2}",
                entry.budget_cap_usd
            )));
        }
        entry.prompt_tokens += prompt_tokens;
        entry.completion_tokens += completion_tokens;
        entry.total_cost_usd += cost;
        Ok(entry.clone())
    }

    pub fn snapshot(&self, tenant_id: &str, default_cap: f64) -> TenantUsage {
        self.usage
            .lock()
            .get(tenant_id)
            .cloned()
            .unwrap_or_else(|| TenantUsage {
                tenant_id: tenant_id.to_string(),
                prompt_tokens: 0,
                completion_tokens: 0,
                total_cost_usd: 0.0,
                budget_cap_usd: default_cap,
            })
    }
}
