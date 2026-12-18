//! Live Axum WebSocket Endpoints: WS /ws/voice/{session_id} and WS /ws/events.

use std::sync::Arc;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    response::IntoResponse,
};
use serde_json::{json, Value};

use agentmesh_core::runtime::AgentMeshRuntime;

pub async fn voice_ws_handler(
    ws: WebSocketUpgrade,
    Path(session_id): Path<String>,
    State(rt): State<Arc<AgentMeshRuntime>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_voice_socket(socket, session_id, rt))
}

async fn handle_voice_socket(mut socket: WebSocket, session_id: String, rt: Arc<AgentMeshRuntime>) {
    while let Some(Ok(msg)) = socket.recv().await {
        match msg {
            Message::Text(txt) => {
                let parsed: Value = serde_json::from_str(&txt).unwrap_or_else(|_| json!({}));
                let kind = parsed.get("type").and_then(|v| v.as_str()).unwrap_or("");
                let reply = match kind {
                    "audio_frame" => {
                        let data = parsed.get("data").and_then(|v| v.as_str()).unwrap_or("");
                        let vad = rt.voice.ingest_audio_frame(&session_id, data.as_bytes());
                        json!({ "type": "vad_state", "vad": vad })
                    }
                    "end_of_turn" => {
                        let tr = parsed
                            .get("transcript")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Check order ORD-1001");
                        let barge = parsed
                            .get("bargeInAfterChunks")
                            .and_then(|v| v.as_u64())
                            .map(|v| v as usize);
                        match rt
                            .voice
                            .process_turn(&rt.default_tenant, &session_id, tr, barge)
                        {
                            Ok(turn) => {
                                rt.call_archive.record_turn(
                                    &session_id,
                                    "ACC-901",
                                    &turn.transcript,
                                    &turn.reply,
                                );
                                json!({ "type": "voice_turn_result", "turn": turn })
                            }
                            Err(e) => json!({ "type": "error", "detail": e.to_string() }),
                        }
                    }
                    "barge_in" => {
                        let ack = rt.voice.trigger_barge_in(&session_id);
                        json!({ "type": "barge_in_ack", "ack": ack })
                    }
                    other => {
                        json!({ "type": "error", "detail": format!("Unknown frame type '{other}'") })
                    }
                };
                if socket.send(Message::Text(reply.to_string())).await.is_err() {
                    break;
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
}

pub async fn events_ws_handler(
    ws: WebSocketUpgrade,
    State(rt): State<Arc<AgentMeshRuntime>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_events_socket(socket, rt))
}

async fn handle_events_socket(mut socket: WebSocket, rt: Arc<AgentMeshRuntime>) {
    let mut rx = rt.events.subscribe();
    let recent = rt.events.recent(None, 5);
    let _ = socket
        .send(Message::Text(
            json!({ "type": "snapshot", "events": recent }).to_string(),
        ))
        .await;

    while let Ok(ev) = rx.recv().await {
        let line = json!({ "type": "event", "event": ev }).to_string();
        if socket.send(Message::Text(line)).await.is_err() {
            break;
        }
    }
}

// WebSocket voice & event stream handlers v0.76.0
