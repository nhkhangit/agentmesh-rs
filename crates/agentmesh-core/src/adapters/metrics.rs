//! Feature #32: Per-Adapter Health Monitor & Latency Histogram (P50/P95/P99).

use std::collections::HashMap;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterLatencySummary {
    pub adapter_id: String,
    pub calls: usize,
    pub errors: usize,
    pub p50_ms: u64,
    pub p95_ms: u64,
    pub p99_ms: u64,
}

#[derive(Debug, Default)]
struct Series {
    samples_ms: Vec<u64>,
    errors: usize,
}

#[derive(Debug, Default)]
pub struct AdapterTelemetry {
    series: Mutex<HashMap<String, Series>>,
}

impl AdapterTelemetry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, adapter_id: &str, latency_ms: u64, ok: bool) {
        let mut guard = self.series.lock();
        let entry = guard.entry(adapter_id.to_string()).or_default();
        if entry.samples_ms.len() >= 1024 {
            entry.samples_ms.remove(0);
        }
        entry.samples_ms.push(latency_ms);
        if !ok {
            entry.errors += 1;
        }
    }

    pub fn report(&self) -> Vec<AdapterLatencySummary> {
        let guard = self.series.lock();
        let mut out: Vec<AdapterLatencySummary> = guard
            .iter()
            .map(|(id, s)| {
                let mut sorted = s.samples_ms.clone();
                sorted.sort_unstable();
                AdapterLatencySummary {
                    adapter_id: id.clone(),
                    calls: sorted.len(),
                    errors: s.errors,
                    p50_ms: percentile(&sorted, 50),
                    p95_ms: percentile(&sorted, 95),
                    p99_ms: percentile(&sorted, 99),
                }
            })
            .collect();
        out.sort_by(|a, b| a.adapter_id.cmp(&b.adapter_id));
        out
    }
}

fn percentile(sorted: &[u64], pct: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) * pct) / 100;
    sorted[idx]
}
