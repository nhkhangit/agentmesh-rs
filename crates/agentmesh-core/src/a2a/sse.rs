//! Feature #45: A2A v1.0 JSON-RPC Server & message/stream SSE Event Generator.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::a2a::models::{default_agent_card, AgentCard};
use crate::a2a::router::DelegationRouter;
use crate::a2a::tracer::TraceCollector;
use crate::kernel::tenant::TenantContext;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SseFrame {
    pub event: String,
    pub data: Value,
}

#[derive(Debug, Clone)]
pub struct A2AServer {
    pub router: Arc<DelegationRouter>,
    pub tracer: Arc<TraceCollector>,
}

impl A2AServer {
    pub fn agent_card(&self, base_url: &str) -> AgentCard {
        default_agent_card(base_url)
    }

    pub fn handle_jsonrpc(&self, tenant: &TenantContext, req: &Value) -> Value {
        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        match method {
            "message/send" => {
                let text = extract_text_from_params(&params);
                let msg_id = params
                    .pointer("/message/messageId")
                    .and_then(|v| v.as_str());
                let ctx_id = params
                    .pointer("/message/contextId")
                    .and_then(|v| v.as_str());
                match self.router.dispatch(tenant, &text, msg_id, ctx_id) {
                    Ok(task) => {
                        let trace_id = task.metadata["traceparent"]
                            .as_str()
                            .unwrap_or("trace-root")
                            .to_string();
                        self.tracer.record_span(
                            &trace_id,
                            None,
                            "a2a.message/send",
                            "orchestrator",
                            "ok",
                            12,
                            180,
                            json!({ "task_id": task.id }),
                        );
                        json!({ "jsonrpc": "2.0", "id": id, "result": task })
                    }
                    Err(e) => rpc_error(id, -32001, &e.to_string()),
                }
            }
            "tasks/get" => {
                let tid = params.get("id").and_then(|v| v.as_str()).unwrap_or("");
                match self.router.store.get(tid) {
                    Ok(task) => json!({ "jsonrpc": "2.0", "id": id, "result": task }),
                    Err(e) => rpc_error(id, -32004, &e.to_string()),
                }
            }
            "tasks/cancel" => {
                let tid = params.get("id").and_then(|v| v.as_str()).unwrap_or("");
                match self.router.store.cancel(tid) {
                    Ok(task) => json!({ "jsonrpc": "2.0", "id": id, "result": task }),
                    Err(e) => rpc_error(id, -32004, &e.to_string()),
                }
            }
            other => rpc_error(id, -32601, &format!("method '{other}' not found")),
        }
    }

    pub fn stream_request(&self, tenant: &TenantContext, req: &Value) -> Vec<SseFrame> {
        let id = req.get("id").cloned().unwrap_or(json!(1));
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
        let text = extract_text_from_params(&params);
        let msg_id = params
            .pointer("/message/messageId")
            .and_then(|v| v.as_str());
        let ctx_id = params
            .pointer("/message/contextId")
            .and_then(|v| v.as_str());

        let mut frames = vec![SseFrame {
            event: "status".into(),
            data: json!({ "id": id, "state": "TASK_STATE_WORKING" }),
        }];

        match self.router.dispatch(tenant, &text, msg_id, ctx_id) {
            Ok(task) => {
                if let Some(hops) = task.metadata["delegationTrace"].as_array() {
                    for hop in hops {
                        frames.push(SseFrame {
                            event: "delegation".into(),
                            data: hop.clone(),
                        });
                    }
                }
                frames.push(SseFrame {
                    event: "result".into(),
                    data: json!({ "jsonrpc": "2.0", "id": id, "result": task }),
                });
            }
            Err(e) => {
                frames.push(SseFrame {
                    event: "error".into(),
                    data: rpc_error(id, -32001, &e.to_string()),
                });
            }
        }
        frames
    }
}

fn extract_text_from_params(params: &Value) -> String {
    params
        .pointer("/message/parts/0/text")
        .and_then(|v| v.as_str())
        .or_else(|| params.get("text").and_then(|v| v.as_str()))
        .unwrap_or("Check order ORD-1001 and recommend Enterprise upgrade")
        .to_string()
}

fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}
