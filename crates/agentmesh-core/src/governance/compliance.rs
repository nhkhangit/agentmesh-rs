//! Feature #19: GDPR/SOC2 Data Residency & Compliance Export Gate.

use serde::{Deserialize, Serialize};

use crate::governance::pii::redact_pii_and_secrets;
use crate::kernel::tenant::TenantContext;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResidencyPolicy {
    pub allowed_regions: Vec<String>,
    pub enforce_pii_redaction_on_export: bool,
}

impl Default for ResidencyPolicy {
    fn default() -> Self {
        Self {
            allowed_regions: vec![
                "us-east-1".into(),
                "eu-central-1".into(),
                "ap-southeast-1".into(),
            ],
            enforce_pii_redaction_on_export: true,
        }
    }
}

impl ResidencyPolicy {
    pub fn check_tenant(&self, tenant: &TenantContext) -> MeshResult<()> {
        if self.allowed_regions.iter().any(|r| r == &tenant.region) {
            Ok(())
        } else {
            Err(MeshError::Forbidden(format!(
                "data residency policy blocks region '{}'",
                tenant.region
            )))
        }
    }

    pub fn sanitize_for_export(&self, payload: &str) -> String {
        if self.enforce_pii_redaction_on_export {
            redact_pii_and_secrets(payload).sanitized
        } else {
            payload.to_string()
        }
    }
}
