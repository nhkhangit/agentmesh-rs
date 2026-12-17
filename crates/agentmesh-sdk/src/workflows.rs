//! Typed A2A Dispatch, Durable Workflows, HITL Triage, Voice & Adapter Calls.

use serde_json::{json, Value};

use crate::client::{AgentMeshClient, SdkResult};

impl AgentMeshClient {
    pub async fn dispatch_a2a(
        &self,
        prompt: &str,
        message_id: Option<&str>,
    ) -> SdkResult<Value> {
        self.post_json(
            "/a2a/jsonrpc",
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "message/send",
                "params": {
                    "message": {
                        "messageId": message_id,
                        "role": "ROLE_USER",
                        "parts": [{ "text": prompt }]
                    }
                }
            }),
        )
        .await
    }

    pub async fn start_workflow(
        &self,
        name: &str,
        pause_at_step: Option<usize>,
    ) -> SdkResult<Value> {
        self.post_json(
            "/api/v1/workflows/start",
            &json!({ "name": name, "pause_at_step": pause_at_step }),
        )
        .await
    }

    pub async fn steer_workflow(
        &self,
        run_id: &str,
        instruction: &str,
        hitl_id: Option<&str>,
    ) -> SdkResult<Value> {
        self.post_json(
            &format!("/api/v1/workflows/{run_id}/steer"),
            &json!({ "instruction": instruction, "hitl_id": hitl_id }),
        )
        .await
    }

    pub async fn decide_hitl(
        &self,
        item_id: &str,
        decision: &str,
        note: Option<&str>,
    ) -> SdkResult<Value> {
        self.post_json(
            &format!("/api/v1/hitl/{item_id}/decide"),
            &json!({ "decision": decision, "note": note }),
        )
        .await
    }

    pub async fn voice_turn(
        &self,
        session_id: &str,
        transcript: &str,
        barge_in_after_chunks: Option<usize>,
    ) -> SdkResult<Value> {
        self.post_json(
            "/api/v1/voice/turn",
            &json!({
                "sessionId": session_id,
                "transcript": transcript,
                "bargeInAfterChunks": barge_in_after_chunks
            }),
        )
        .await
    }

    pub async fn invoke_adapter(
        &self,
        adapter_id: &str,
        action: &str,
        params: Value,
    ) -> SdkResult<Value> {
        self.post_json(
            &format!("/api/v1/adapters/{adapter_id}/invoke"),
            &json!({ "action": action, "params": params }),
        )
        .await
    }
}
