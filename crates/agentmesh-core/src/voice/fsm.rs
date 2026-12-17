//! Full-Duplex Voice Session State Machine & PCM/RMS Voice Activity Detection (VAD).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VoiceState {
    Idle,
    Listening,
    Thinking,
    Speaking,
    Interrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VadFrameResult {
    pub rms_energy: f64,
    pub voice_active: bool,
    pub silence_frames: u32,
    pub end_of_turn_detected: bool,
    pub state: VoiceState,
}

#[derive(Debug, Clone)]
pub struct VadSessionState {
    pub session_id: String,
    pub state: VoiceState,
    pub speech_threshold: f64,
    pub silence_trigger_frames: u32,
    pub consecutive_silence: u32,
    pub speech_seen: bool,
}

impl VadSessionState {
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            state: VoiceState::Idle,
            speech_threshold: 0.04,
            silence_trigger_frames: 2,
            consecutive_silence: 0,
            speech_seen: false,
        }
    }

    pub fn ingest_frame(&mut self, bytes: &[u8]) -> VadFrameResult {
        let rms = compute_rms_energy(bytes);
        let voice_active = rms >= self.speech_threshold;
        if voice_active {
            self.speech_seen = true;
            self.consecutive_silence = 0;
            self.state = VoiceState::Listening;
        } else if self.speech_seen {
            self.consecutive_silence += 1;
        }
        let end_of_turn_detected =
            self.speech_seen && self.consecutive_silence >= self.silence_trigger_frames;
        if end_of_turn_detected {
            self.state = VoiceState::Thinking;
            self.speech_seen = false;
            self.consecutive_silence = 0;
        }
        VadFrameResult {
            rms_energy: (rms * 10_000.0).round() / 10_000.0,
            voice_active,
            silence_frames: self.consecutive_silence,
            end_of_turn_detected,
            state: self.state,
        }
    }
}

pub fn compute_rms_energy(bytes: &[u8]) -> f64 {
    if bytes.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = bytes
        .iter()
        .map(|&b| {
            let centered = (f64::from(b) - 32.0) / 128.0;
            centered * centered
        })
        .sum();
    (sum_sq / bytes.len() as f64).sqrt()
}
