//! MCP Resource Subscriptions Tracker (`resources/subscribe` & `resources/unsubscribe`).

use std::collections::HashSet;

use parking_lot::RwLock;

#[derive(Debug, Default)]
pub struct SubscriptionRegistry {
    uris: RwLock<HashSet<String>>,
}

impl SubscriptionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn subscribe(&self, uri: &str) -> bool {
        self.uris.write().insert(uri.to_string())
    }

    pub fn unsubscribe(&self, uri: &str) -> bool {
        self.uris.write().remove(uri)
    }

    pub fn active(&self) -> Vec<String> {
        let mut out: Vec<String> = self.uris.read().iter().cloned().collect();
        out.sort();
        out
    }
}
