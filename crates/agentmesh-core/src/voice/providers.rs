//! Pluggable Speech-to-Text (STT) & Text-to-Speech (TTS) Provider Traits + Deterministic Engines.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsChunk {
    pub chunk_index: usize,
    pub text: String,
    pub bytes_len: usize,
    pub duration_ms: u64,
}

pub trait SttProvider: Send + Sync {
    fn transcribe(&self, audio_bytes: &[u8], hint: Option<&str>) -> String;
}

pub trait TtsProvider: Send + Sync {
    fn synthesize_chunks(&self, reply_text: &str) -> Vec<TtsChunk>;
}

#[derive(Debug, Default, Clone)]
pub struct DeterministicSpeechEngine;

impl SttProvider for DeterministicSpeechEngine {
    fn transcribe(&self, audio_bytes: &[u8], hint: Option<&str>) -> String {
        if let Some(h) = hint {
            if !h.trim().is_empty() {
                return h.trim().to_string();
            }
        }
        let s = String::from_utf8_lossy(audio_bytes).trim().to_string();
        if s.is_empty() {
            "Check order ORD-1001 status and Enterprise SLA upgrade".into()
        } else {
            s
        }
    }
}

impl TtsProvider for DeterministicSpeechEngine {
    fn synthesize_chunks(&self, reply_text: &str) -> Vec<TtsChunk> {
        let clean = reply_text.replace("**", "").replace('`', "");
        let words: Vec<&str> = clean.split_whitespace().collect();
        if words.is_empty() {
            return Vec::new();
        }
        words
            .chunks(14)
            .enumerate()
            .map(|(i, chunk)| {
                let text = chunk.join(" ");
                let len = text.len() * 160;
                TtsChunk {
                    chunk_index: i + 1,
                    text,
                    bytes_len: len,
                    duration_ms: (chunk.len() as u64 * 120).max(180),
                }
            })
            .collect()
    }
}
