//! Feature #16: Tamper-Evident SHA-256 Hash-Chained Audit Ledger.

use std::sync::Arc;

use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::kernel::wal::WalStore;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub seq: u64,
    pub timestamp: String,
    pub tenant_id: String,
    pub actor: String,
    pub role: String,
    pub action: String,
    pub target: String,
    pub outcome: String,
    pub pii_redactions: usize,
    pub latency_ms: u64,
    pub prev_hash: String,
    pub entry_hash: String,
}

#[derive(Debug)]
pub struct AuditLedger {
    events: Mutex<Vec<AuditEvent>>,
    wal: Arc<WalStore>,
}

impl AuditLedger {
    pub fn new(wal: Arc<WalStore>) -> Self {
        let mut replayed = Vec::new();
        for rec in wal.read_stream("audit") {
            if let Ok(ev) = serde_json::from_value::<AuditEvent>(rec.payload) {
                replayed.push(ev);
            }
        }
        Self {
            events: Mutex::new(replayed),
            wal,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        tenant_id: &str,
        actor: &str,
        role: &str,
        action: &str,
        target: &str,
        outcome: &str,
        pii_redactions: usize,
        latency_ms: u64,
    ) -> AuditEvent {
        let mut guard = self.events.lock();
        let seq = (guard.len() as u64) + 1;
        let prev_hash = guard
            .last()
            .map(|e| e.entry_hash.clone())
            .unwrap_or_else(|| "0".repeat(64));
        let timestamp = Utc::now().to_rfc3339();
        let entry_hash = compute_hash(
            seq, &timestamp, tenant_id, actor, action, target, outcome, &prev_hash,
        );
        let ev = AuditEvent {
            seq,
            timestamp,
            tenant_id: tenant_id.into(),
            actor: actor.into(),
            role: role.into(),
            action: action.into(),
            target: target.into(),
            outcome: outcome.into(),
            pii_redactions,
            latency_ms,
            prev_hash,
            entry_hash,
        };
        if let Ok(val) = serde_json::to_value(&ev) {
            let _ = self.wal.append("audit", val);
        }
        guard.push(ev.clone());
        ev
    }

    pub fn recent(&self, tenant_id: &str, limit: usize) -> Vec<AuditEvent> {
        self.events
            .lock()
            .iter()
            .rev()
            .filter(|e| e.tenant_id == tenant_id)
            .take(limit)
            .cloned()
            .collect()
    }

    pub fn verify_chain(&self) -> (bool, usize) {
        let guard = self.events.lock();
        let mut expected_prev = "0".repeat(64);
        for ev in guard.iter() {
            if ev.prev_hash != expected_prev {
                return (false, guard.len());
            }
            let recomputed = compute_hash(
                ev.seq,
                &ev.timestamp,
                &ev.tenant_id,
                &ev.actor,
                &ev.action,
                &ev.target,
                &ev.outcome,
                &ev.prev_hash,
            );
            if recomputed != ev.entry_hash {
                return (false, guard.len());
            }
            expected_prev = ev.entry_hash.clone();
        }
        (true, guard.len())
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_hash(
    seq: u64,
    timestamp: &str,
    tenant_id: &str,
    actor: &str,
    action: &str,
    target: &str,
    outcome: &str,
    prev_hash: &str,
) -> String {
    let mut hasher = Sha256::new();
    let line =
        format!("{seq}|{timestamp}|{tenant_id}|{actor}|{action}|{target}|{outcome}|{prev_hash}");
    hasher.update(line.as_bytes());
    hex::encode(hasher.finalize())
}
