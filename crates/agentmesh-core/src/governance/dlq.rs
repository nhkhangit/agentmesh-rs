//! Feature #14: Exponential Backoff Retry & Replayable Dead-Letter Queue (DLQ).

use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub base_delay_ms: u64,
    pub max_delay_ms: u64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            base_delay_ms: 150,
            max_delay_ms: 4_000,
        }
    }
}

impl RetryPolicy {
    pub fn backoff_ms(&self, attempt: u32) -> u64 {
        let exp = 1_u64.checked_shl(attempt.min(10)).unwrap_or(1024);
        (self.base_delay_ms.saturating_mul(exp)).min(self.max_delay_ms)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeadLetterItem {
    pub id: String,
    pub target: String,
    pub payload: serde_json::Value,
    pub error: String,
    pub attempts: u32,
    pub failed_at: String,
    pub replayed: bool,
}

#[derive(Debug, Default)]
pub struct DeadLetterQueue {
    items: Mutex<Vec<DeadLetterItem>>,
}

impl DeadLetterQueue {
    pub fn new() -> Self {
        Self {
            items: Mutex::new(Vec::new()),
        }
    }

    pub fn push(
        &self,
        id: &str,
        target: &str,
        payload: serde_json::Value,
        error: &str,
        attempts: u32,
    ) {
        self.items.lock().push(DeadLetterItem {
            id: id.to_string(),
            target: target.to_string(),
            payload,
            error: error.to_string(),
            attempts,
            failed_at: Utc::now().to_rfc3339(),
            replayed: false,
        });
    }

    pub fn list(&self) -> Vec<DeadLetterItem> {
        self.items.lock().clone()
    }

    pub fn mark_replayed(&self, id: &str) -> MeshResult<DeadLetterItem> {
        let mut guard = self.items.lock();
        let item = guard
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or_else(|| MeshError::NotFound(format!("DLQ item '{id}' not found")))?;
        item.replayed = true;
        Ok(item.clone())
    }
}
