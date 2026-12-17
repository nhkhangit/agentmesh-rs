//! Feature #12: Per-Tenant Adaptive Token-Bucket Rate Limiter.

use std::collections::HashMap;
use std::time::Instant;

use parking_lot::Mutex;

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone)]
struct Bucket {
    tokens: f64,
    last_refill: Instant,
}

#[derive(Debug)]
pub struct RateLimiter {
    capacity: f64,
    refill_per_sec: f64,
    buckets: Mutex<HashMap<String, Bucket>>,
}

impl RateLimiter {
    pub fn per_minute(rpm: u32) -> Self {
        let cap = f64::from(rpm.max(1));
        Self {
            capacity: cap,
            refill_per_sec: cap / 60.0,
            buckets: Mutex::new(HashMap::new()),
        }
    }

    pub fn check_and_consume(&self, key: &str, cost: u32) -> MeshResult<u32> {
        let mut guard = self.buckets.lock();
        let now = Instant::now();
        let entry = guard.entry(key.to_string()).or_insert_with(|| Bucket {
            tokens: self.capacity,
            last_refill: now,
        });

        let elapsed = now.duration_since(entry.last_refill).as_secs_f64();
        entry.tokens = (entry.tokens + elapsed * self.refill_per_sec).min(self.capacity);
        entry.last_refill = now;

        let need = f64::from(cost);
        if entry.tokens >= need {
            entry.tokens -= need;
            Ok(entry.tokens.floor() as u32)
        } else {
            Err(MeshError::RateLimited(format!(
                "rate limit exceeded for '{key}'"
            )))
        }
    }
}
