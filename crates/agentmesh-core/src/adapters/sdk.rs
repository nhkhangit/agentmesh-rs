//! Feature #20: Pluggable EnterpriseAdapter Trait & Registry.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::kernel::tenant::TenantContext;
use crate::{MeshError, MeshResult};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterHealth {
    pub adapter_id: String,
    pub healthy: bool,
    pub detail: String,
}

pub trait EnterpriseAdapter: Send + Sync {
    fn id(&self) -> &str;
    fn description(&self) -> &str;
    fn actions(&self) -> Vec<String>;
    fn invoke<'a>(
        &'a self,
        tenant: &'a TenantContext,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>>;

    fn health(&self) -> AdapterHealth {
        AdapterHealth {
            adapter_id: self.id().to_string(),
            healthy: true,
            detail: "operational".into(),
        }
    }
}

#[derive(Default)]
pub struct AdapterRegistry {
    adapters: RwLock<HashMap<String, Arc<dyn EnterpriseAdapter>>>,
}

impl std::fmt::Debug for AdapterRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdapterRegistry")
            .field("count", &self.adapters.read().len())
            .finish()
    }
}

impl AdapterRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&self, adapter: Arc<dyn EnterpriseAdapter>) {
        self.adapters
            .write()
            .insert(adapter.id().to_string(), adapter);
    }

    pub fn get(&self, id: &str) -> MeshResult<Arc<dyn EnterpriseAdapter>> {
        self.adapters
            .read()
            .get(id)
            .cloned()
            .ok_or_else(|| MeshError::NotFound(format!("adapter '{id}' not registered")))
    }

    pub fn list_metadata(&self) -> Vec<Value> {
        let mut out: Vec<(String, Value)> = self
            .adapters
            .read()
            .values()
            .map(|a| {
                (
                    a.id().to_string(),
                    serde_json::json!({
                        "id": a.id(),
                        "description": a.description(),
                        "actions": a.actions(),
                        "health": a.health(),
                    }),
                )
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out.into_iter().map(|(_, v)| v).collect()
    }
}
