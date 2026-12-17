//! Feature #8: Health Probe Controller (Live/Ready) & Graceful Shutdown Coordinator.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthSnapshot {
    pub status: String,
    pub ready: bool,
    pub draining: bool,
    pub uptime_seconds: u64,
    pub version: String,
}

#[derive(Debug)]
pub struct HealthController {
    started_at: Instant,
    ready: AtomicBool,
    draining: AtomicBool,
    shutdown_tx: watch::Sender<bool>,
}

impl Default for HealthController {
    fn default() -> Self {
        Self::new()
    }
}

impl HealthController {
    pub fn new() -> Self {
        let (shutdown_tx, _) = watch::channel(false);
        Self {
            started_at: Instant::now(),
            ready: AtomicBool::new(true),
            draining: AtomicBool::new(false),
            shutdown_tx,
        }
    }

    pub fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::SeqCst);
    }

    pub fn begin_drain(&self) {
        self.draining.store(true, Ordering::SeqCst);
        self.ready.store(false, Ordering::SeqCst);
        let _ = self.shutdown_tx.send(true);
    }

    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst) && !self.draining.load(Ordering::SeqCst)
    }

    pub fn subscribe_shutdown(&self) -> watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    pub fn snapshot(&self) -> HealthSnapshot {
        let draining = self.draining.load(Ordering::SeqCst);
        let ready = self.is_ready();
        HealthSnapshot {
            status: if ready { "ok" } else { "draining" }.into(),
            ready,
            draining,
            uptime_seconds: self.started_at.elapsed().as_secs(),
            version: crate::VERSION.into(),
        }
    }
}
