//! Feature #31: Adapter Dry-Run & Structured Field Diff Simulator.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldChange {
    pub field: String,
    pub before: Value,
    pub after: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DryRunDiff {
    pub adapter_id: String,
    pub action: String,
    pub would_mutate: bool,
    pub changes: Vec<FieldChange>,
}

pub fn compute_json_diff(
    adapter_id: &str,
    action: &str,
    before: &Value,
    after: &Value,
) -> DryRunDiff {
    let mut changes = Vec::new();
    match (before.as_object(), after.as_object()) {
        (Some(b_map), Some(a_map)) => {
            for (k, a_val) in a_map {
                let b_val = b_map.get(k).cloned().unwrap_or(Value::Null);
                if &b_val != a_val {
                    changes.push(FieldChange {
                        field: k.clone(),
                        before: b_val,
                        after: a_val.clone(),
                    });
                }
            }
        }
        _ => {
            if before != after {
                changes.push(FieldChange {
                    field: "$".into(),
                    before: before.clone(),
                    after: after.clone(),
                });
            }
        }
    }
    DryRunDiff {
        adapter_id: adapter_id.to_string(),
        action: action.to_string(),
        would_mutate: !changes.is_empty(),
        changes,
    }
}
