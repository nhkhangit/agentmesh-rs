//! Feature #27: Outbound Signed Webhook & Notification Adapter (Slack/Teams/Email/Webhook).

use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::adapters::sdk::{BoxFuture, EnterpriseAdapter};
use crate::governance::webhook::sign_webhook;
use crate::kernel::tenant::TenantContext;
use crate::kernel::trace::new_id;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationDispatch {
    pub id: String,
    pub channel: String,
    pub destination: String,
    pub summary: String,
    pub hmac_signature: String,
    pub dispatched_at: String,
}

#[derive(Debug)]
pub struct NotifierAdapter {
    signing_secret: String,
    dispatches: Mutex<Vec<NotificationDispatch>>,
}

impl Default for NotifierAdapter {
    fn default() -> Self {
        Self::new("agentmesh-outbound-webhook-secret")
    }
}

impl NotifierAdapter {
    pub fn new(signing_secret: impl Into<String>) -> Self {
        Self {
            signing_secret: signing_secret.into(),
            dispatches: Mutex::new(Vec::new()),
        }
    }

    pub fn dispatch(
        &self,
        channel: &str,
        destination: &str,
        summary: &str,
    ) -> MeshResult<NotificationDispatch> {
        let ts = Utc::now().timestamp();
        let body = serde_json::to_vec(&json!({
            "channel": channel,
            "destination": destination,
            "summary": summary,
        }))
        .unwrap_or_default();
        let sig = sign_webhook(&self.signing_secret, ts, &body)?;
        let item = NotificationDispatch {
            id: new_id("ntf"),
            channel: channel.into(),
            destination: destination.into(),
            summary: summary.into(),
            hmac_signature: sig,
            dispatched_at: Utc::now().to_rfc3339(),
        };
        self.dispatches.lock().push(item.clone());
        Ok(item)
    }

    pub fn history(&self, limit: usize) -> Vec<NotificationDispatch> {
        self.dispatches
            .lock()
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }
}

impl EnterpriseAdapter for NotifierAdapter {
    fn id(&self) -> &str {
        "notifier"
    }

    fn description(&self) -> &str {
        "Signed Slack/Teams/Webhook outbound enterprise notification dispatcher"
    }

    fn actions(&self) -> Vec<String> {
        vec!["dispatch".into(), "history".into()]
    }

    fn invoke<'a>(
        &'a self,
        _tenant: &'a TenantContext,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>> {
        Box::pin(async move {
            match action {
                "dispatch" => {
                    let ch = params["channel"].as_str().unwrap_or("slack");
                    let dst = params["destination"].as_str().unwrap_or("#ops-alerts");
                    let msg = params["summary"]
                        .as_str()
                        .ok_or_else(|| MeshError::Validation("missing summary".into()))?;
                    let res = self.dispatch(ch, dst, msg)?;
                    Ok(serde_json::to_value(res).unwrap_or(Value::Null))
                }
                "history" => Ok(json!({ "dispatches": self.history(20) })),
                _ => Err(MeshError::Validation(format!(
                    "unsupported notifier action '{action}'"
                ))),
            }
        })
    }
}
