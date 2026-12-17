//! Feature #44: Langfuse-Style Nested Trace Waterfall & Span Collector.

use std::collections::VecDeque;

use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::kernel::trace::new_id;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceSpan {
    pub span_id: String,
    pub parent_span_id: Option<String>,
    pub trace_id: String,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub duration_ms: u64,
    pub tokens: u64,
    pub attributes: Value,
    pub timestamp: String,
}

#[derive(Debug)]
pub struct TraceCollector {
    spans: Mutex<VecDeque<TraceSpan>>,
    capacity: usize,
}

impl Default for TraceCollector {
    fn default() -> Self {
        Self::new(500)
    }
}

impl TraceCollector {
    pub fn new(capacity: usize) -> Self {
        Self {
            spans: Mutex::new(VecDeque::with_capacity(capacity)),
            capacity: capacity.max(32),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_span(
        &self,
        trace_id: &str,
        parent_span_id: Option<&str>,
        name: &str,
        kind: &str,
        status: &str,
        duration_ms: u64,
        tokens: u64,
        attributes: Value,
    ) -> TraceSpan {
        let span = TraceSpan {
            span_id: new_id("sp"),
            parent_span_id: parent_span_id.map(ToString::to_string),
            trace_id: trace_id.to_string(),
            name: name.to_string(),
            kind: kind.to_string(),
            status: status.to_string(),
            duration_ms,
            tokens,
            attributes,
            timestamp: Utc::now().to_rfc3339(),
        };
        let mut guard = self.spans.lock();
        if guard.len() >= self.capacity {
            guard.pop_front();
        }
        guard.push_back(span.clone());
        span
    }

    pub fn recent(&self, limit: usize) -> Vec<TraceSpan> {
        self.spans
            .lock()
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }
}
