//! Register a custom Rust EnterpriseAdapter directly into AgentMesh.

use std::sync::Arc;

use agentmesh_core::adapters::sdk::{BoxFuture, EnterpriseAdapter};
use agentmesh_core::kernel::tenant::TenantContext;
use agentmesh_core::MeshResult;
use agentmesh_sdk::EmbeddedAgentMesh;
use serde_json::{json, Value};

struct BillingQuotaAdapter;

impl EnterpriseAdapter for BillingQuotaAdapter {
    fn id(&self) -> &str {
        "billing_quota"
    }

    fn description(&self) -> &str {
        "Custom real-time invoice and seat usage adapter"
    }

    fn actions(&self) -> Vec<String> {
        vec!["check".into()]
    }

    fn invoke<'a>(
        &'a self,
        tenant: &'a TenantContext,
        _action: &'a str,
        _params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>> {
        Box::pin(async move {
            Ok(json!({ "tenant": tenant.tenant_id, "seats_used": 84, "seats_limit": 100 }))
        })
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mesh = EmbeddedAgentMesh::boot(false)?;
    mesh.register_custom_adapter(Arc::new(BillingQuotaAdapter));
    let adapter = mesh.runtime.adapters.get("billing_quota")?;
    let out = adapter
        .invoke(&mesh.runtime.default_tenant, "check", json!({}))
        .await?;
    println!("Custom adapter output: {out}");
    Ok(())
}
