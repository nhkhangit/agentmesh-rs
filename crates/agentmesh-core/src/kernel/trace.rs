//! Feature #6: W3C TraceContext (traceparent) & Correlation ID Generator.

use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use rand::RngCore;
use serde::{Deserialize, Serialize};

static SEQ: AtomicU64 = AtomicU64::new(1);

pub fn new_id(prefix: &str) -> String {
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = Utc::now().timestamp_millis();
    let rnd: u32 = rand::thread_rng().next_u32() & 0xffff;
    format!("{prefix}_{ts}_{seq}_{rnd:04x}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceContext {
    pub trace_id: String,
    pub parent_span_id: String,
    pub sampled: bool,
}

impl TraceContext {
    pub fn new_root() -> Self {
        let mut t = [0_u8; 16];
        let mut s = [0_u8; 8];
        let mut rng = rand::thread_rng();
        rng.fill_bytes(&mut t);
        rng.fill_bytes(&mut s);
        Self {
            trace_id: hex::encode(t),
            parent_span_id: hex::encode(s),
            sampled: true,
        }
    }

    pub fn from_traceparent(header: &str) -> Option<Self> {
        let parts: Vec<&str> = header.trim().split('-').collect();
        if parts.len() != 4 {
            return None;
        }
        let version = parts[0];
        let trace_id = parts[1];
        let parent_id = parts[2];
        let flags = parts[3];
        if version.len() != 2
            || trace_id.len() != 32
            || parent_id.len() != 16
            || flags.len() != 2
            || trace_id.chars().all(|c| c == '0')
            || !trace_id.chars().all(|c| c.is_ascii_hexdigit())
            || !parent_id.chars().all(|c| c.is_ascii_hexdigit())
        {
            return None;
        }
        let sampled = (u8::from_str_radix(flags, 16).ok()? & 0x01) == 0x01;
        Some(Self {
            trace_id: trace_id.to_ascii_lowercase(),
            parent_span_id: parent_id.to_ascii_lowercase(),
            sampled,
        })
    }

    pub fn to_traceparent(&self) -> String {
        let flags = if self.sampled { "01" } else { "00" };
        format!("00-{}-{}-{flags}", self.trace_id, self.parent_span_id)
    }

    pub fn child_span_id(&self) -> String {
        let mut s = [0_u8; 8];
        rand::thread_rng().fill_bytes(&mut s);
        hex::encode(s)
    }
}
