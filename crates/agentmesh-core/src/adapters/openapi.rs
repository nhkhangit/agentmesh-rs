//! Feature #25: Universal OpenAPI/REST HTTP Connector with SSRF Allowlist & Circuit Breaker.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use url::Url;

use crate::adapters::sdk::{BoxFuture, EnterpriseAdapter};
use crate::governance::resilience::CircuitBreakerRegistry;
use crate::kernel::tenant::TenantContext;
use crate::{MeshError, MeshResult};

#[derive(Debug)]
pub struct OpenApiHttpAdapter {
    allowed_hosts: Vec<String>,
    breakers: Arc<CircuitBreakerRegistry>,
    client: reqwest::Client,
}

impl OpenApiHttpAdapter {
    pub fn new(allowed_hosts: Vec<String>, breakers: Arc<CircuitBreakerRegistry>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap_or_default();
        Self {
            allowed_hosts,
            breakers,
            client,
        }
    }

    pub fn validate_target_url(&self, raw_url: &str) -> MeshResult<Url> {
        let url =
            Url::parse(raw_url).map_err(|e| MeshError::Validation(format!("invalid URL: {e}")))?;
        let scheme = url.scheme();
        if scheme != "http" && scheme != "https" {
            return Err(MeshError::Forbidden(
                "only http/https URLs permitted".into(),
            ));
        }
        let host = url
            .host_str()
            .ok_or_else(|| MeshError::Validation("URL missing host".into()))?;
        if !self
            .allowed_hosts
            .iter()
            .any(|h| h.eq_ignore_ascii_case(host))
        {
            return Err(MeshError::Forbidden(format!(
                "SSRF guard blocked host '{host}'"
            )));
        }
        Ok(url)
    }

    pub async fn request_json(
        &self,
        method: &str,
        raw_url: &str,
        payload: Option<Value>,
    ) -> MeshResult<Value> {
        let url = self.validate_target_url(raw_url)?;
        let breaker_key = format!("openapi:{}", url.host_str().unwrap_or("unknown"));
        self.breakers.allow(&breaker_key)?;

        let req = match method.to_ascii_uppercase().as_str() {
            "GET" => self.client.get(url.as_str()),
            "POST" => {
                let b = self.client.post(url.as_str());
                if let Some(body) = payload {
                    b.json(&body)
                } else {
                    b
                }
            }
            other => {
                return Err(MeshError::Validation(format!(
                    "unsupported HTTP method '{other}'"
                )));
            }
        };

        match req.send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if status >= 500 {
                    self.breakers.record_failure(&breaker_key);
                    return Err(MeshError::Adapter(format!(
                        "upstream returned server error status {status}"
                    )));
                }
                self.breakers.record_success(&breaker_key);
                let text = resp.text().await.unwrap_or_default();
                let body = serde_json::from_str::<Value>(&text).unwrap_or(Value::String(text));
                Ok(json!({ "status": status, "body": body }))
            }
            Err(err) => {
                self.breakers.record_failure(&breaker_key);
                Err(MeshError::Adapter(format!("HTTP request failed: {err}")))
            }
        }
    }
}

impl EnterpriseAdapter for OpenApiHttpAdapter {
    fn id(&self) -> &str {
        "openapi"
    }

    fn description(&self) -> &str {
        "SSRF-guarded OpenAPI/REST HTTP connector protected by Circuit Breaker"
    }

    fn actions(&self) -> Vec<String> {
        vec!["get".into(), "post".into()]
    }

    fn invoke<'a>(
        &'a self,
        _tenant: &'a TenantContext,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>> {
        Box::pin(async move {
            let url = params["url"]
                .as_str()
                .ok_or_else(|| MeshError::Validation("missing url".into()))?;
            match action {
                "get" => self.request_json("GET", url, None).await,
                "post" => {
                    self.request_json("POST", url, Some(params["body"].clone()))
                        .await
                }
                _ => Err(MeshError::Validation(format!(
                    "unsupported OpenAPI action '{action}'"
                ))),
            }
        })
    }
}
