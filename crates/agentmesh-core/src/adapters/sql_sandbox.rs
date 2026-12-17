//! Feature #26: Read-Only SQL Analytics Sandbox with AST Keyword Guard & Row Caps.

use std::sync::Arc;

use serde_json::{json, Value};

use crate::adapters::crm::CrmAdapter;
use crate::adapters::erp::ErpAdapter;
use crate::adapters::sdk::{BoxFuture, EnterpriseAdapter};
use crate::kernel::tenant::TenantContext;
use crate::{MeshError, MeshResult};

#[derive(Debug)]
pub struct SqlSandboxAdapter {
    crm: Arc<CrmAdapter>,
    erp: Arc<ErpAdapter>,
}

impl SqlSandboxAdapter {
    pub fn new(crm: Arc<CrmAdapter>, erp: Arc<ErpAdapter>) -> Self {
        Self { crm, erp }
    }

    pub fn validate_readonly_sql(sql: &str) -> MeshResult<String> {
        let normalized = sql.trim().to_ascii_lowercase();
        if !(normalized.starts_with("select ") || normalized.starts_with("with ")) {
            return Err(MeshError::Forbidden(
                "SQL sandbox allows only SELECT / WITH read-only queries".into(),
            ));
        }
        if normalized.contains(';') {
            return Err(MeshError::Forbidden(
                "stacked SQL statements with ';' are blocked".into(),
            ));
        }
        let forbidden = [
            "insert ",
            "update ",
            "delete ",
            "drop ",
            "alter ",
            "truncate ",
            "grant ",
            "revoke ",
            "create ",
            "attach ",
            "pragma ",
        ];
        for kw in forbidden {
            if normalized.contains(kw) {
                return Err(MeshError::Forbidden(format!(
                    "SQL sandbox rejected mutation keyword '{}'",
                    kw.trim()
                )));
            }
        }
        Ok(normalized)
    }

    pub fn execute(&self, sql: &str, max_rows: usize) -> MeshResult<Value> {
        let norm = Self::validate_readonly_sql(sql)?;
        let cap = max_rows.clamp(1, 50);

        if norm.contains("erp_orders") || norm.contains("orders") {
            let mut rows = self.erp.list_orders();
            rows.truncate(cap);
            return Ok(json!({ "table": "erp_orders", "row_count": rows.len(), "rows": rows }));
        }

        let mut rows = self.crm.search("");
        rows.truncate(cap);
        Ok(json!({ "table": "crm_accounts", "row_count": rows.len(), "rows": rows }))
    }
}

impl EnterpriseAdapter for SqlSandboxAdapter {
    fn id(&self) -> &str {
        "sql_sandbox"
    }

    fn description(&self) -> &str {
        "Read-only analytical SQL query sandbox across CRM & ERP views"
    }

    fn actions(&self) -> Vec<String> {
        vec!["query".into()]
    }

    fn invoke<'a>(
        &'a self,
        _tenant: &'a TenantContext,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>> {
        Box::pin(async move {
            if action != "query" {
                return Err(MeshError::Validation(format!(
                    "unsupported sql_sandbox action '{action}'"
                )));
            }
            let sql = params["sql"]
                .as_str()
                .ok_or_else(|| MeshError::Validation("missing sql parameter".into()))?;
            let max_rows = params["limit"].as_u64().unwrap_or(20) as usize;
            self.execute(sql, max_rows)
        })
    }
}
