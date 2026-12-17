//! Feature #5: Distributed In-Process Event Bus & Replay Ring Buffer.

use std::collections::VecDeque;

use chrono::Utc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshEvent {
    pub id: String,
    pub topic: String,
    pub tenant_id: String,
    pub timestamp: String,
    pub payload: serde_json::Value,
}

#[derive(Debug)]
pub struct EventBus {
    tx: broadcast::Sender<MeshEvent>,
    history: Mutex<VecDeque<MeshEvent>>,
    capacity: usize,
}

impl EventBus {
    pub fn new(channel_capacity: usize, replay_capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(channel_capacity.max(16));
        Self {
            tx,
            history: Mutex::new(VecDeque::with_capacity(replay_capacity)),
            capacity: replay_capacity.max(16),
        }
    }

    pub fn publish(
        &self,
        id: impl Into<String>,
        topic: impl Into<String>,
        tenant_id: impl Into<String>,
        payload: serde_json::Value,
    ) -> MeshEvent {
        let ev = MeshEvent {
            id: id.into(),
            topic: topic.into(),
            tenant_id: tenant_id.into(),
            timestamp: Utc::now().to_rfc3339(),
            payload,
        };
        {
            let mut hist = self.history.lock();
            if hist.len() >= self.capacity {
                hist.pop_front();
            }
            hist.push_back(ev.clone());
        }
        let _ = self.tx.send(ev.clone());
        ev
    }

    pub fn subscribe(&self) -> broadcast::Receiver<MeshEvent> {
        self.tx.subscribe()
    }

    pub fn recent(&self, topic_prefix: Option<&str>, limit: usize) -> Vec<MeshEvent> {
        let hist = self.history.lock();
        hist.iter()
            .rev()
            .filter(|e| match topic_prefix {
                Some(prefix) => e.topic.starts_with(prefix),
                None => true,
            })
            .take(limit)
            .cloned()
            .collect()
    }
}
