//! Feature #13: Three-State Circuit Breaker (Closed -> Open -> HalfOpen).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CircuitState {
    Closed,
    Open,
    HalfOpen,
}

#[derive(Debug, Clone)]
struct BreakerEntry {
    state: CircuitState,
    failures: u32,
    opened_at: Option<Instant>,
}

#[derive(Debug)]
pub struct CircuitBreakerRegistry {
    failure_threshold: u32,
    recovery_timeout: Duration,
    entries: Mutex<HashMap<String, BreakerEntry>>,
}

impl CircuitBreakerRegistry {
    pub fn new(failure_threshold: u32, recovery_timeout_ms: u64) -> Self {
        Self {
            failure_threshold: failure_threshold.max(1),
            recovery_timeout: Duration::from_millis(recovery_timeout_ms.max(10)),
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub fn allow(&self, target: &str) -> MeshResult<CircuitState> {
        let mut guard = self.entries.lock();
        let entry = guard.entry(target.to_string()).or_insert(BreakerEntry {
            state: CircuitState::Closed,
            failures: 0,
            opened_at: None,
        });
        if entry.state == CircuitState::Open {
            if let Some(opened) = entry.opened_at {
                if opened.elapsed() >= self.recovery_timeout {
                    entry.state = CircuitState::HalfOpen;
                    return Ok(CircuitState::HalfOpen);
                }
            }
            return Err(MeshError::CircuitOpen(target.to_string()));
        }
        Ok(entry.state)
    }

    pub fn record_success(&self, target: &str) {
        let mut guard = self.entries.lock();
        let entry = guard.entry(target.to_string()).or_insert(BreakerEntry {
            state: CircuitState::Closed,
            failures: 0,
            opened_at: None,
        });
        entry.state = CircuitState::Closed;
        entry.failures = 0;
        entry.opened_at = None;
    }

    pub fn record_failure(&self, target: &str) -> CircuitState {
        let mut guard = self.entries.lock();
        let entry = guard.entry(target.to_string()).or_insert(BreakerEntry {
            state: CircuitState::Closed,
            failures: 0,
            opened_at: None,
        });
        entry.failures += 1;
        if entry.failures >= self.failure_threshold || entry.state == CircuitState::HalfOpen {
            entry.state = CircuitState::Open;
            entry.opened_at = Some(Instant::now());
        }
        entry.state
    }

    pub fn state_of(&self, target: &str) -> CircuitState {
        let mut guard = self.entries.lock();
        if let Some(entry) = guard.get_mut(target) {
            if entry.state == CircuitState::Open {
                if let Some(opened) = entry.opened_at {
                    if opened.elapsed() >= self.recovery_timeout {
                        entry.state = CircuitState::HalfOpen;
                    }
                }
            }
            return entry.state;
        }
        CircuitState::Closed
    }
}
