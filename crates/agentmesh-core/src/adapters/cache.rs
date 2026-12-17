//! Feature #30: Tenant-Scoped Keyed Response Cache with TTL & Hit-Rate Telemetry.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone)]
struct CachedEntry {
    value: Value,
    expires_at: Instant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    pub entries: usize,
    pub hits: u64,
    pub misses: u64,
    pub hit_rate_percent: f64,
}

#[derive(Debug)]
pub struct TenantResponseCache {
    ttl: Duration,
    max_entries: usize,
    entries: Mutex<HashMap<String, CachedEntry>>,
    hits: AtomicU64,
    misses: AtomicU64,
}

impl TenantResponseCache {
    pub fn new(ttl_secs: u64, max_entries: usize) -> Self {
        Self {
            ttl: Duration::from_secs(ttl_secs.max(1)),
            max_entries: max_entries.max(8),
            entries: Mutex::new(HashMap::new()),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
        }
    }

    pub fn get(&self, tenant_id: &str, key: &str) -> Option<Value> {
        let composite = format!("{tenant_id}::{key}");
        let mut guard = self.entries.lock();
        if let Some(found) = guard.get(&composite) {
            if Instant::now() < found.expires_at {
                self.hits.fetch_add(1, Ordering::Relaxed);
                return Some(found.value.clone());
            }
            guard.remove(&composite);
        }
        self.misses.fetch_add(1, Ordering::Relaxed);
        None
    }

    pub fn put(&self, tenant_id: &str, key: &str, value: Value) {
        let composite = format!("{tenant_id}::{key}");
        let mut guard = self.entries.lock();
        if guard.len() >= self.max_entries {
            if let Some(first_key) = guard.keys().next().cloned() {
                guard.remove(&first_key);
            }
        }
        guard.insert(
            composite,
            CachedEntry {
                value,
                expires_at: Instant::now() + self.ttl,
            },
        );
    }

    pub fn stats(&self) -> CacheStats {
        let hits = self.hits.load(Ordering::Relaxed);
        let misses = self.misses.load(Ordering::Relaxed);
        let total = hits + misses;
        let hit_rate_percent = if total > 0 {
            ((hits as f64 / total as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        };
        CacheStats {
            entries: self.entries.lock().len(),
            hits,
            misses,
            hit_rate_percent,
        }
    }
}
