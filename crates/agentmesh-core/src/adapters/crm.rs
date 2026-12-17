//! Feature #21: CRM Customer 360 Enterprise Adapter (Fictional Enterprise Dataset).

use std::collections::HashMap;

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::adapters::sdk::{BoxFuture, EnterpriseAdapter};
use crate::governance::pii::redact_pii_and_secrets;
use crate::kernel::tenant::TenantContext;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrmAccount {
    pub account_id: String,
    pub company_name: String,
    pub tier: String,
    pub arr_usd: f64,
    pub health_score: u8,
    pub lifecycle_stage: String,
    pub primary_contact_email: String,
    pub region: String,
}

#[derive(Debug)]
pub struct CrmAdapter {
    accounts: RwLock<HashMap<String, CrmAccount>>,
}

impl Default for CrmAdapter {
    fn default() -> Self {
        Self::new_seeded()
    }
}

impl CrmAdapter {
    pub fn new_seeded() -> Self {
        let mut map = HashMap::new();
        for acc in [
            CrmAccount {
                account_id: "ACC-901".into(),
                company_name: "Nova Retail Group".into(),
                tier: "Enterprise".into(),
                arr_usd: 185_000.0,
                health_score: 91,
                lifecycle_stage: "expansion_ready".into(),
                primary_contact_email: "vp.ops@novaretail.example".into(),
                region: "ap-southeast-1".into(),
            },
            CrmAccount {
                account_id: "ACC-902".into(),
                company_name: "Apex Dynamics".into(),
                tier: "Growth".into(),
                arr_usd: 64_000.0,
                health_score: 76,
                lifecycle_stage: "active_support".into(),
                primary_contact_email: "platform@apexdynamics.example".into(),
                region: "us-east-1".into(),
            },
            CrmAccount {
                account_id: "ACC-903".into(),
                company_name: "Meridian Logistics".into(),
                tier: "Enterprise".into(),
                arr_usd: 240_000.0,
                health_score: 58,
                lifecycle_stage: "churn_risk".into(),
                primary_contact_email: "cto@meridianlogistics.example".into(),
                region: "eu-central-1".into(),
            },
            CrmAccount {
                account_id: "ACC-904".into(),
                company_name: "Cobalt Cloud Corp".into(),
                tier: "Starter".into(),
                arr_usd: 18_500.0,
                health_score: 88,
                lifecycle_stage: "onboarding".into(),
                primary_contact_email: "eng@cobaltcloud.example".into(),
                region: "us-east-1".into(),
            },
        ] {
            map.insert(acc.account_id.clone(), acc);
        }
        Self {
            accounts: RwLock::new(map),
        }
    }

    pub fn search(&self, query: &str) -> Vec<CrmAccount> {
        let q = query.trim().to_ascii_lowercase();
        let mut out: Vec<CrmAccount> = self
            .accounts
            .read()
            .values()
            .filter(|a| {
                q.is_empty()
                    || a.account_id.to_ascii_lowercase().contains(&q)
                    || a.company_name.to_ascii_lowercase().contains(&q)
                    || a.tier.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        out.sort_by(|a, b| a.account_id.cmp(&b.account_id));
        out
    }

    pub fn get_redacted(&self, account_id: &str) -> MeshResult<CrmAccount> {
        let mut acc = self
            .accounts
            .read()
            .get(account_id)
            .cloned()
            .ok_or_else(|| MeshError::NotFound(format!("CRM account '{account_id}' not found")))?;
        acc.primary_contact_email = redact_pii_and_secrets(&acc.primary_contact_email).sanitized;
        Ok(acc)
    }

    pub fn upsert(&self, account: CrmAccount) -> CrmAccount {
        self.accounts
            .write()
            .insert(account.account_id.clone(), account.clone());
        account
    }
}

impl EnterpriseAdapter for CrmAdapter {
    fn id(&self) -> &str {
        "crm"
    }

    fn description(&self) -> &str {
        "CRM Customer 360 accounts, ARR tiers, health scores & lifecycle updates"
    }

    fn actions(&self) -> Vec<String> {
        vec!["lookup".into(), "search".into(), "upsert".into()]
    }

    fn invoke<'a>(
        &'a self,
        _tenant: &'a TenantContext,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>> {
        Box::pin(async move {
            match action {
                "lookup" => {
                    let id = params["account_id"]
                        .as_str()
                        .ok_or_else(|| MeshError::Validation("missing account_id".into()))?;
                    Ok(serde_json::to_value(self.get_redacted(id)?).unwrap_or(Value::Null))
                }
                "search" => {
                    let q = params["query"].as_str().unwrap_or("");
                    let list = self.search(q);
                    Ok(json!({ "accounts": list, "count": list.len() }))
                }
                "upsert" => {
                    let acc: CrmAccount = serde_json::from_value(params)
                        .map_err(|e| MeshError::Validation(format!("invalid CRM payload: {e}")))?;
                    let saved = self.upsert(acc);
                    Ok(serde_json::to_value(saved).unwrap_or(Value::Null))
                }
                _ => Err(MeshError::Validation(format!(
                    "unsupported CRM action '{action}'"
                ))),
            }
        })
    }
}
