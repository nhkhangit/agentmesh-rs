//! Feature #43: Multi-Provider LLM Router & Fallback Chain.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmProviderProfile {
    pub name: String,
    pub model: String,
    pub priority: u8,
    pub max_latency_ms: u64,
    pub healthy: bool,
}

#[derive(Debug, Clone)]
pub struct LlmRouter {
    profiles: Vec<LlmProviderProfile>,
}

impl Default for LlmRouter {
    fn default() -> Self {
        Self::new_default()
    }
}

impl LlmRouter {
    pub fn new_default() -> Self {
        Self {
            profiles: vec![
                LlmProviderProfile {
                    name: "local-deterministic".into(),
                    model: "agentmesh-grounded-v1".into(),
                    priority: 1,
                    max_latency_ms: 15,
                    healthy: true,
                },
                LlmProviderProfile {
                    name: "aws-bedrock".into(),
                    model: "claude-3.7-sonnet".into(),
                    priority: 2,
                    max_latency_ms: 1200,
                    healthy: true,
                },
                LlmProviderProfile {
                    name: "openai-compatible".into(),
                    model: "gpt-4o-mini".into(),
                    priority: 3,
                    max_latency_ms: 900,
                    healthy: true,
                },
            ],
        }
    }

    pub fn select_best(&self, cost_sensitive: bool) -> LlmProviderProfile {
        let mut active: Vec<LlmProviderProfile> = self
            .profiles
            .iter()
            .filter(|p| p.healthy)
            .cloned()
            .collect();
        if cost_sensitive {
            active.sort_by_key(|p| p.max_latency_ms);
        } else {
            active.sort_by_key(|p| p.priority);
        }
        active
            .into_iter()
            .next()
            .unwrap_or_else(|| self.profiles[0].clone())
    }

    pub fn profiles(&self) -> &[LlmProviderProfile] {
        &self.profiles
    }
}
