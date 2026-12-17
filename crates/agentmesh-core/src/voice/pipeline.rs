//! End-to-End Voice Turn Pipeline (VAD -> STT -> A2A Supervisor -> Chunked TTS + Barge-In).

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::a2a::router::DelegationRouter;
use crate::kernel::event_bus::EventBus;
use crate::kernel::tenant::TenantContext;
use crate::kernel::trace::new_id;
use crate::voice::barge_in::{BargeInAck, BargeInController};
use crate::voice::fsm::{VadFrameResult, VadSessionState, VoiceState};
use crate::voice::providers::{DeterministicSpeechEngine, SttProvider, TtsChunk, TtsProvider};
use crate::MeshResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceTurnMetrics {
    pub stt_latency_ms: u64,
    pub agent_latency_ms: u64,
    pub tts_first_byte_ms: u64,
    pub audio_chunks_emitted: usize,
    pub interrupted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceTurnResult {
    pub session_id: String,
    pub state: VoiceState,
    pub transcript: String,
    pub reply: String,
    pub task_id: String,
    pub chunks: Vec<TtsChunk>,
    pub metrics: VoiceTurnMetrics,
}

pub struct VoiceGateway {
    pub router: Arc<DelegationRouter>,
    pub events: Arc<EventBus>,
    pub barge_in: Arc<BargeInController>,
    sessions: Mutex<HashMap<String, VadSessionState>>,
    stt: Arc<dyn SttProvider>,
    tts: Arc<dyn TtsProvider>,
}

impl std::fmt::Debug for VoiceGateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceGateway")
            .field("active_sessions", &self.sessions.lock().len())
            .finish()
    }
}

impl VoiceGateway {
    pub fn new(router: Arc<DelegationRouter>, events: Arc<EventBus>) -> Self {
        let engine = Arc::new(DeterministicSpeechEngine);
        Self {
            router,
            events,
            barge_in: Arc::new(BargeInController::new()),
            sessions: Mutex::new(HashMap::new()),
            stt: engine.clone(),
            tts: engine,
        }
    }

    pub fn ingest_audio_frame(&self, session_id: &str, bytes: &[u8]) -> VadFrameResult {
        let mut guard = self.sessions.lock();
        let sess = guard
            .entry(session_id.to_string())
            .or_insert_with(|| VadSessionState::new(session_id));
        sess.ingest_frame(bytes)
    }

    pub fn trigger_barge_in(&self, session_id: &str) -> BargeInAck {
        let mut guard = self.sessions.lock();
        let sess = guard
            .entry(session_id.to_string())
            .or_insert_with(|| VadSessionState::new(session_id));
        sess.state = VoiceState::Listening;
        self.barge_in.trigger(session_id)
    }

    pub fn process_turn(
        &self,
        tenant: &TenantContext,
        session_id: &str,
        transcript_or_audio: &str,
        barge_in_after_chunks: Option<usize>,
    ) -> MeshResult<VoiceTurnResult> {
        self.barge_in.reset(session_id);
        let t_stt = Instant::now();
        let transcript = self
            .stt
            .transcribe(transcript_or_audio.as_bytes(), Some(transcript_or_audio));
        let stt_ms = t_stt.elapsed().as_millis().max(2) as u64;

        let t_agent = Instant::now();
        let task = self
            .router
            .dispatch(tenant, &transcript, None, Some(session_id))?;
        let agent_ms = t_agent.elapsed().as_millis().max(3) as u64;

        let reply = task
            .history
            .get(1)
            .and_then(|m| m.parts.first())
            .and_then(|p| p.text.clone())
            .unwrap_or_default();

        let all_chunks = self.tts.synthesize_chunks(&reply);
        let cancel_token = self.barge_in.token(session_id);
        let mut emitted = Vec::new();
        let mut interrupted = false;

        for (idx, ch) in all_chunks.into_iter().enumerate() {
            if cancel_token.load(Ordering::SeqCst) {
                interrupted = true;
                break;
            }
            emitted.push(ch);
            if let Some(limit) = barge_in_after_chunks {
                if idx + 1 >= limit {
                    interrupted = true;
                    break;
                }
            }
        }

        let final_state = if interrupted {
            VoiceState::Interrupted
        } else {
            VoiceState::Idle
        };
        self.sessions
            .lock()
            .entry(session_id.to_string())
            .or_insert_with(|| VadSessionState::new(session_id))
            .state = final_state;

        let res = VoiceTurnResult {
            session_id: session_id.to_string(),
            state: final_state,
            transcript,
            reply,
            task_id: task.id,
            metrics: VoiceTurnMetrics {
                stt_latency_ms: stt_ms,
                agent_latency_ms: agent_ms,
                tts_first_byte_ms: stt_ms + agent_ms + 8,
                audio_chunks_emitted: emitted.len(),
                interrupted,
            },
            chunks: emitted,
        };

        self.events.publish(
            new_id("ev"),
            "voice.turn.completed",
            &tenant.tenant_id,
            serde_json::json!({
                "session_id": session_id,
                "interrupted": res.metrics.interrupted,
                "chunks": res.metrics.audio_chunks_emitted
            }),
        );
        Ok(res)
    }
}
