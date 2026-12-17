//! Live MCP Chatbot Intervention Call Log & Replay Inspector.

use std::collections::VecDeque;

use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpCallRecord {
    pub id: u64,
    pub client_profile: String,
    pub method: String,
    pub tool_or_uri: String,
    pub arguments: Value,
    pub ok: bool,
    pub duration_ms: u64,
    pub timestamp: String,
}

#[derive(Debug)]
pub struct McpInspector {
    calls: Mutex<VecDeque<McpCallRecord>>,
    seq: Mutex<u64>,
    capacity: usize,
}

impl Default for McpInspector {
    fn default() -> Self {
        Self::new(200)
    }
}

impl McpInspector {
    pub fn new(capacity: usize) -> Self {
        Self {
            calls: Mutex::new(VecDeque::with_capacity(capacity)),
            seq: Mutex::new(0),
            capacity: capacity.max(16),
        }
    }

    pub fn record(
        &self,
        profile: &str,
        method: &str,
        target: &str,
        arguments: Value,
        ok: bool,
        duration_ms: u64,
    ) -> McpCallRecord {
        let mut s = self.seq.lock();
        *s += 1;
        let rec = McpCallRecord {
            id: *s,
            client_profile: profile.to_string(),
            method: method.to_string(),
            tool_or_uri: target.to_string(),
            arguments,
            ok,
            duration_ms,
            timestamp: Utc::now().to_rfc3339(),
        };
        let mut guard = self.calls.lock();
        if guard.len() >= self.capacity {
            guard.pop_front();
        }
        guard.push_back(rec.clone());
        rec
    }

    pub fn recent(&self, limit: usize) -> Vec<McpCallRecord> {
        self.calls
            .lock()
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }
}
