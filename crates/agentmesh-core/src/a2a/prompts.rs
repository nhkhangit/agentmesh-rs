//! Feature #40: Semver Prompt Template Registry with Variable Interpolation & Rollback.

use std::collections::HashMap;

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptTemplate {
    pub id: String,
    pub version: String,
    pub body: String,
}

#[derive(Debug)]
pub struct PromptRegistry {
    versions: RwLock<HashMap<String, Vec<PromptTemplate>>>,
}

impl Default for PromptRegistry {
    fn default() -> Self {
        Self::new_seeded()
    }
}

impl PromptRegistry {
    pub fn new_seeded() -> Self {
        let mut map = HashMap::new();
        map.insert(
            "customer-care-triage".into(),
            vec![PromptTemplate {
                id: "customer-care-triage".into(),
                version: "1.0.0".into(),
                body: "Investigate order {{order_id}} for {{company}} and propose SLA credit if breached.".into(),
            }],
        );
        map.insert(
            "sales-expansion".into(),
            vec![PromptTemplate {
                id: "sales-expansion".into(),
                version: "1.0.0".into(),
                body: "Qualify {{company}} ({{tier}}) for Enterprise AI Fabric upgrade using ROI projections.".into(),
            }],
        );
        Self {
            versions: RwLock::new(map),
        }
    }

    pub fn register(&self, tpl: PromptTemplate) {
        self.versions
            .write()
            .entry(tpl.id.clone())
            .or_default()
            .push(tpl);
    }

    pub fn render(&self, id: &str, vars: &[(&str, &str)]) -> MeshResult<String> {
        let guard = self.versions.read();
        let tpl = guard
            .get(id)
            .and_then(|v| v.last())
            .ok_or_else(|| MeshError::NotFound(format!("prompt template '{id}' not found")))?;
        let mut out = tpl.body.clone();
        for (k, v) in vars {
            out = out.replace(&format!("{{{{{k}}}}}"), v);
        }
        Ok(out)
    }

    pub fn list_latest(&self) -> Vec<PromptTemplate> {
        let mut out: Vec<PromptTemplate> = self
            .versions
            .read()
            .values()
            .filter_map(|v| v.last().cloned())
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }
}
