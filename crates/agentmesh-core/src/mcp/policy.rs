//! Per-Chatbot MCP RBAC Scope Profiles (readonly-analyst, ops-copilot, cto-admin).

use serde::{Deserialize, Serialize};

use crate::governance::rbac::{Principal, RbacPolicy, Role};
use crate::kernel::tenant::TenantContext;
use crate::MeshResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChatbotProfile {
    ReadonlyAnalyst,
    OpsCopilot,
    CtoAdmin,
}

impl ChatbotProfile {
    pub fn to_role(self) -> Role {
        match self {
            Self::ReadonlyAnalyst => Role::ResearchAnalyst,
            Self::OpsCopilot => Role::SupportAgent,
            Self::CtoAdmin => Role::CtoOperator,
        }
    }

    pub fn authorize_tool(
        self,
        tenant: &TenantContext,
        required_scope: &str,
    ) -> MeshResult<()> {
        let mut policy = RbacPolicy::new();
        policy.allow_scope(Role::SupportAgent, "workflow:write");
        policy.allow_scope(Role::SupportAgent, "workflow:steer");
        policy.allow_scope(Role::SupportAgent, "notify:write");

        let principal = Principal {
            id: format!("mcp-chatbot-{:?}", self),
            role: self.to_role(),
            tenant_id: tenant.tenant_id.clone(),
            attributes: Default::default(),
        };
        policy.check(&principal, tenant, required_scope)
    }
}
