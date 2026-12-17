//! Typed WebSocket Voice AI Frame Contracts.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientVoiceFrame {
    AudioFrame { data: String },
    EndOfTurn { transcript: String },
    BargeIn,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerVoiceFrame {
    VadState { payload: Value },
    VoiceTurnResult { payload: Value },
    BargeInAck { payload: Value },
    Error { detail: String },
}
