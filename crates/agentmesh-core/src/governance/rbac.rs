//! Feature #9: RBAC + ABAC Policy Engine (Role + Wildcard Resource Scopes).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::kernel::tenant::TenantContext;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Viewer,
    SupportAgent,
    SalesAdvisor,
    ResearchAnalyst,
    Admin,
    CtoOperator,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Principal {
    pub id: String,
    pub role: Role,
    pub tenant_id: String,
    pub attributes: HashMap<String, String>,
}

impl Principal {
    pub fn service_admin(tenant_id: impl Into<String>) -> Self {
        Self {
            id: "svc-cto-admin".into(),
            role: Role::CtoOperator,
            tenant_id: tenant_id.into(),
            attributes: HashMap::new(),
        }
    }
}

#[derive(Debug, Default)]
pub struct RbacPolicy {
    custom_allows: HashMap<Role, Vec<String>>,
}

impl RbacPolicy {
    pub fn new() -> Self {
        Self {
            custom_allows: HashMap::new(),
        }
    }

    pub fn allow_scope(&mut self, role: Role, scope: impl Into<String>) {
        self.custom_allows
            .entry(role)
            .or_default()
            .push(scope.into());
    }

    pub fn default_scopes(role: Role) -> &'static [&'static str] {
        match role {
            Role::Viewer => &["read:catalog", "read:roi", "read:rag"],
            Role::SupportAgent => &[
                "read:*",
                "crm:read",
                "erp:read",
                "helpdesk:write",
                "a2a:dispatch",
                "voice:turn",
            ],
            Role::SalesAdvisor => &[
                "read:*",
                "crm:read",
                "crm:write",
                "erp:read",
                "a2a:dispatch",
                "voice:turn",
            ],
            Role::ResearchAnalyst => &[
                "read:*",
                "rag:read",
                "rag:write",
                "sql:read",
                "a2a:dispatch",
            ],
            Role::Admin | Role::CtoOperator => &["*"],
        }
    }

    pub fn check(
        &self,
        principal: &Principal,
        tenant: &TenantContext,
        scope: &str,
    ) -> MeshResult<()> {
        if principal.tenant_id != tenant.tenant_id && principal.role != Role::CtoOperator {
            return Err(MeshError::Forbidden(format!(
                "cross-tenant access denied for principal '{}'",
                principal.id
            )));
        }
        let allowed = Self::default_scopes(principal.role)
            .iter()
            .any(|pat| matches_scope(pat, scope))
            || self
                .custom_allows
                .get(&principal.role)
                .map(|list| list.iter().any(|pat| matches_scope(pat, scope)))
                .unwrap_or(false);

        if allowed {
            Ok(())
        } else {
            Err(MeshError::Forbidden(format!(
                "role '{:?}' lacks scope '{scope}'",
                principal.role
            )))
        }
    }
}

fn matches_scope(pattern: &str, scope: &str) -> bool {
    if pattern == "*" || pattern == scope {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        return scope.starts_with(prefix);
    }
    false
}
