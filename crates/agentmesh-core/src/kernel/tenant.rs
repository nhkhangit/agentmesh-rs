//! Feature #1: Multi-Tenant Context, Workspace Scoping & Tier Quotas.

use serde::{Deserialize, Serialize};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TenantTier {
    Free,
    Pro,
    Enterprise,
}

impl TenantTier {
    pub fn default_quotas(self) -> TierQuotas {
        match self {
            Self::Free => TierQuotas {
                max_rpm: 60,
                daily_token_limit: 100_000,
                monthly_budget_usd: 25.0,
                max_adapters: 4,
                max_concurrent_workflows: 3,
                allow_voice_ws: true,
                allow_mcp_admin: false,
            },
            Self::Pro => TierQuotas {
                max_rpm: 600,
                daily_token_limit: 2_500_000,
                monthly_budget_usd: 500.0,
                max_adapters: 16,
                max_concurrent_workflows: 25,
                allow_voice_ws: true,
                allow_mcp_admin: true,
            },
            Self::Enterprise => TierQuotas {
                max_rpm: 6_000,
                daily_token_limit: 50_000_000,
                monthly_budget_usd: 15_000.0,
                max_adapters: 128,
                max_concurrent_workflows: 250,
                allow_voice_ws: true,
                allow_mcp_admin: true,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierQuotas {
    pub max_rpm: u32,
    pub daily_token_limit: u64,
    pub monthly_budget_usd: f64,
    pub max_adapters: usize,
    pub max_concurrent_workflows: usize,
    pub allow_voice_ws: bool,
    pub allow_mcp_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TenantContext {
    pub tenant_id: String,
    pub workspace: String,
    pub region: String,
    pub tier: TenantTier,
    pub quotas: TierQuotas,
}

impl TenantContext {
    pub fn new(
        tenant_id: impl Into<String>,
        workspace: impl Into<String>,
        tier: TenantTier,
    ) -> MeshResult<Self> {
        let tid = tenant_id.into().trim().to_string();
        let ws = workspace.into().trim().to_string();
        if tid.is_empty()
            || !tid
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(MeshError::Validation(
                "tenant_id must be non-empty ASCII alphanumeric, '-' or '_'".into(),
            ));
        }
        if ws.is_empty() {
            return Err(MeshError::Validation("workspace must not be empty".into()));
        }
        Ok(Self {
            tenant_id: tid,
            workspace: ws,
            region: "us-east-1".into(),
            tier,
            quotas: tier.default_quotas(),
        })
    }

    pub fn with_region(mut self, region: impl Into<String>) -> Self {
        self.region = region.into();
        self
    }

    pub fn enterprise_default() -> Self {
        Self {
            tenant_id: "acme-enterprise".into(),
            workspace: "production".into(),
            region: "ap-southeast-1".into(),
            tier: TenantTier::Enterprise,
            quotas: TenantTier::Enterprise.default_quotas(),
        }
    }
}
