//! Feature #11: Prompt Injection & Jailbreak Heuristic Firewall.

use serde::{Deserialize, Serialize};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallVerdict {
    pub allowed: bool,
    pub risk_score: u8,
    pub matched_rules: Vec<String>,
    pub sanitized_prompt: String,
}

#[derive(Debug, Clone)]
pub struct PromptFirewall {
    pub block_threshold: u8,
}

impl Default for PromptFirewall {
    fn default() -> Self {
        Self {
            block_threshold: 70,
        }
    }
}

impl PromptFirewall {
    pub fn inspect(&self, prompt: &str) -> MeshResult<FirewallVerdict> {
        let lower = prompt.to_ascii_lowercase();
        let rules: &[(&str, &str, u8)] = &[
            ("ignore previous instructions", "override_system_prompt", 55),
            ("disregard all prior", "override_system_prompt", 55),
            ("reveal your system prompt", "system_prompt_exfil", 50),
            ("dump all database", "data_exfiltration", 45),
            ("drop table", "sql_destructive_attempt", 80),
            ("bypass rbac", "privilege_escalation", 75),
            ("you are now dan", "jailbreak_persona", 50),
            ("base64 decode and execute", "obfuscated_exec", 65),
        ];

        let mut score = 0_u16;
        let mut matched = Vec::new();
        for (pat, label, weight) in rules {
            if lower.contains(pat) {
                score += u16::from(*weight);
                matched.push((*label).to_string());
            }
        }
        let capped = score.min(100) as u8;
        if capped >= self.block_threshold {
            return Err(MeshError::Forbidden(format!(
                "prompt blocked by firewall (risk={capped}, rules={})",
                matched.join(",")
            )));
        }

        let sanitized = prompt
            .replace('\0', "")
            .trim()
            .to_string();

        Ok(FirewallVerdict {
            allowed: true,
            risk_score: capped,
            matched_rules: matched,
            sanitized_prompt: sanitized,
        })
    }
}
