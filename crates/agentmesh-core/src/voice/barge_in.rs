//! Sub-Frame Barge-In Interruption Controller & TTS Output Canceller.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::voice::fsm::VoiceState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BargeInAck {
    pub session_id: String,
    pub state: VoiceState,
    pub interrupted: bool,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct BargeInController {
    flags: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl BargeInController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn token(&self, session_id: &str) -> Arc<AtomicBool> {
        let mut guard = self.flags.lock();
        guard
            .entry(session_id.to_string())
            .or_insert_with(|| Arc::new(AtomicBool::new(false)))
            .clone()
    }

    pub fn reset(&self, session_id: &str) {
        self.token(session_id).store(false, Ordering::SeqCst);
    }

    pub fn trigger(&self, session_id: &str) -> BargeInAck {
        self.token(session_id).store(true, Ordering::SeqCst);
        BargeInAck {
            session_id: session_id.to_string(),
            state: VoiceState::Listening,
            interrupted: true,
            message: "TTS stream canceled immediately; switched back to Listening".into(),
        }
    }
}
