//! Axum HTTP/REST/SSE/OpenAPI Server for AgentMesh-RS.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Instant;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        Html, IntoResponse, Redirect, Response,
    },
    routing::{get, post},
    Json, Router,
};
use futures_util::stream;
use serde::Deserialize;
use serde_json::{json, Value};
use tower_http::cors::CorsLayer;

use agentmesh_core::a2a::hitl::TriageState;
use agentmesh_core::adapters::diff::compute_json_diff;
use agentmesh_core::mcp::{config_gen::generate_client_configs, policy::ChatbotProfile};
use agentmesh_core::runtime::AgentMeshRuntime;

use crate::metrics::render_prometheus_metrics;
use crate::ws::{events_ws_handler, voice_ws_handler};

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default = "default_role")]
    pub role: String,
}

fn default_role() -> String {
    "research_analyst".into()
}

const EMBEDDED_LANDING_HTML: &str = include_str!("../assets/landing.html");
const EMBEDDED_INDEX_HTML: &str = include_str!("../assets/index.html");
const EMBEDDED_DOCS_HTML: &str = include_str!("../assets/docs.html");
const EMBEDDED_STYLES_CSS: &str = include_str!("../assets/styles.css");
const EMBEDDED_APP_JS: &str = include_str!("../assets/app.js");
const EMBEDDED_INSTALL_PS1: &str = include_str!("../../../scripts/install.ps1");
const EMBEDDED_INSTALL_SH: &str = include_str!("../../../scripts/install.sh");

pub fn build_app_router(rt: Arc<AgentMeshRuntime>) -> Router {
    build_app_router_with_ui(rt, EMBEDDED_INDEX_HTML)
}

pub fn build_app_router_with_ui(rt: Arc<AgentMeshRuntime>, ui_html: &'static str) -> Router {
    Router::new()
        .route("/", get(|| async { Html(EMBEDDED_LANDING_HTML) }))
        .route("/app", get(move || async move { Html(ui_html) }))
        .route("/app/", get(|| async { Redirect::permanent("../app") }))
        .route("/docs", get(|| async { Html(EMBEDDED_DOCS_HTML) }))
        .route("/docs/", get(|| async { Redirect::permanent("../docs") }))
        .route(
            "/assets/styles.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    EMBEDDED_STYLES_CSS,
                )
            }),
        )
        .route(
            "/assets/app.js",
            get(|| async {
                (
                    [(
                        header::CONTENT_TYPE,
                        "application/javascript; charset=utf-8",
                    )],
                    EMBEDDED_APP_JS,
                )
            }),
        )
        .route(
            "/install.ps1",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                    EMBEDDED_INSTALL_PS1,
                )
            }),
        )
        .route(
            "/install.sh",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/x-shellscript; charset=utf-8")],
                    EMBEDDED_INSTALL_SH,
                )
            }),
        )
        .route("/health", get(health_handler))
        .route("/metrics", get(metrics_handler))
        .route("/openapi.json", get(openapi_handler))
        .route("/.well-known/agent-card.json", get(agent_card_handler))
        .route("/.well-known/agent.json", get(agent_card_handler))
        .route("/a2a/jsonrpc", post(a2a_jsonrpc_handler))
        .route("/mcp", post(mcp_http_handler))
        .route("/ws/voice/:session_id", get(voice_ws_handler))
        .route("/ws/events", get(events_ws_handler))
        .route("/api/v1/features", get(list_features_handler))
        .route(
            "/api/v1/features/:slug/toggle",
            post(toggle_feature_handler),
        )
        .route("/api/v1/adapters", get(list_adapters_handler))
        .route("/api/v1/adapters/:id/invoke", post(invoke_adapter_handler))
        .route("/api/v1/adapters/:id/dry-run", post(dryrun_adapter_handler))
        .route("/api/v1/crm/accounts", get(crm_search_handler))
        .route("/api/v1/erp/orders", get(erp_orders_handler))
        .route("/api/v1/rag/query", get(rag_query_handler))
        .route("/api/v1/workflows", get(list_workflows_handler))
        .route("/api/v1/workflows/start", post(start_workflow_handler))
        .route("/api/v1/workflows/:id/pause", post(pause_workflow_handler))
        .route("/api/v1/workflows/:id/steer", post(steer_workflow_handler))
        .route("/api/v1/hitl", get(list_hitl_handler))
        .route("/api/v1/hitl/:id/decide", post(decide_hitl_handler))
        .route("/api/v1/traces", get(list_traces_handler))
        .route("/api/v1/roi/summary", get(roi_summary_handler))
        .route("/api/v1/audit/recent", get(audit_recent_handler))
        .route("/api/v1/audit/verify", post(audit_verify_handler))
        .route("/api/v1/mcp/tools", get(mcp_tools_handler))
        .route("/api/v1/mcp/inspector", get(mcp_inspector_handler))
        .route("/api/v1/mcp/configs", get(mcp_configs_handler))
        .route("/api/v1/voice/turn", post(voice_turn_handler))
        .route("/api/v1/voice/calls", get(voice_calls_handler))
        .route("/api/v1/evals/run", post(eval_run_handler))
        .layer(CorsLayer::permissive())
        .with_state(rt)
}

async fn health_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let snap = rt.health.snapshot();
    Json(json!({
        "status": snap.status,
        "ready": snap.ready,
        "version": snap.version,
        "uptime_seconds": snap.uptime_seconds,
        "features_enabled": rt.registry.enabled_count(),
        "mcp_tools": rt.mcp.list_tools().len(),
        "protocol": "Rust+Axum+A2A-v1.0+MCP-2025-03-26+VoiceWS"
    }))
}

async fn metrics_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> (StatusCode, String) {
    (StatusCode::OK, render_prometheus_metrics(&rt))
}

async fn openapi_handler() -> Json<Value> {
    Json(openapi_spec())
}

fn public_base_url(headers: &HeaderMap) -> String {
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("http");
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("127.0.0.1:8090");
    let prefix = headers
        .get("x-forwarded-prefix")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim_end_matches('/');
    format!("{proto}://{host}{prefix}")
}

async fn agent_card_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
) -> Json<Value> {
    let card = rt.a2a.agent_card(&public_base_url(&headers));
    Json(serde_json::to_value(card).unwrap_or(Value::Null))
}

async fn a2a_jsonrpc_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    if body.get("method").and_then(|v| v.as_str()) == Some("message/stream") {
        let frames = rt.a2a.stream_request(&rt.default_tenant, &body);
        let events = frames.into_iter().map(|f| {
            let data = serde_json::to_string(&f.data).unwrap_or_default();
            Ok::<Event, Infallible>(Event::default().event(f.event).data(data))
        });
        return Sse::new(stream::iter(events))
            .keep_alive(KeepAlive::default())
            .into_response();
    }
    Json(rt.a2a.handle_jsonrpc(&rt.default_tenant, &body)).into_response()
}

async fn mcp_http_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let profile = match headers
        .get("x-mcp-profile")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("cto-admin")
    {
        "readonly-analyst" => ChatbotProfile::ReadonlyAnalyst,
        "ops-copilot" => ChatbotProfile::OpsCopilot,
        _ => ChatbotProfile::CtoAdmin,
    };
    match rt.mcp.handle_payload(&rt.default_tenant, profile, body) {
        Some(val) => Json(val).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

async fn list_features_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let list = rt.registry.list();
    Json(json!({
        "total": list.len(),
        "enabled": rt.registry.enabled_count(),
        "features": list
    }))
}

async fn toggle_feature_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(slug): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let enabled = body
        .get("enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    match rt.registry.set_enabled(&slug, enabled) {
        Ok(f) => Json(json!({ "feature": f })).into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn list_adapters_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(json!({
        "adapters": rt.adapters.list_metadata(),
        "telemetry": rt.adapter_telemetry.report(),
        "cache": rt.cache.stats(),
    }))
}

async fn invoke_adapter_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let t0 = Instant::now();
    let action = body.get("action").and_then(|v| v.as_str()).unwrap_or("");
    let params = body.get("params").cloned().unwrap_or_else(|| json!({}));
    let Ok(adapter) = rt.adapters.get(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "adapter not found" })),
        )
            .into_response();
    };
    match adapter.invoke(&rt.default_tenant, action, params).await {
        Ok(res) => {
            rt.adapter_telemetry
                .record(&id, t0.elapsed().as_millis().max(1) as u64, true);
            Json(json!({ "adapter": id, "action": action, "result": res })).into_response()
        }
        Err(e) => {
            rt.adapter_telemetry
                .record(&id, t0.elapsed().as_millis().max(1) as u64, false);
            (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response()
        }
    }
}

async fn dryrun_adapter_handler(Path(id): Path<String>, Json(body): Json<Value>) -> Json<Value> {
    let action = body
        .get("action")
        .and_then(|v| v.as_str())
        .unwrap_or("update");
    let before = body.get("before").cloned().unwrap_or_else(|| json!({}));
    let after = body.get("after").cloned().unwrap_or_else(|| json!({}));
    let diff = compute_json_diff(&id, action, &before, &after);
    Json(serde_json::to_value(diff).unwrap_or(Value::Null))
}

async fn crm_search_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Query(q): Query<SearchQuery>,
) -> Json<Value> {
    let accounts = rt.crm.search(&q.q);
    Json(json!({ "accounts": accounts, "count": accounts.len() }))
}

async fn erp_orders_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let orders = rt.erp.list_orders();
    Json(json!({ "orders": orders, "count": orders.len() }))
}

async fn rag_query_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Query(q): Query<SearchQuery>,
) -> Json<Value> {
    let hits = rt.rag.query(&rt.default_tenant.tenant_id, &q.role, &q.q, 4);
    Json(json!({ "hits": hits, "count": hits.len() }))
}

async fn list_workflows_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(json!({ "runs": rt.workflows.list(), "playbooks": rt.playbooks.list() }))
}

async fn start_workflow_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("sla-credit-mitigation");
    let pause = body
        .get("pause_at_step")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize);
    let run = rt
        .workflows
        .start_enterprise_playbook(&rt.default_tenant.tenant_id, name, pause);
    Json(serde_json::to_value(run).unwrap_or(Value::Null))
}

async fn pause_workflow_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let reason = body
        .get("reason")
        .and_then(|v| v.as_str())
        .unwrap_or("Paused from Control Plane UI");
    match rt.workflows.pause(&id, reason) {
        Ok(run) => Json(serde_json::to_value(run).unwrap_or(Value::Null)).into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn steer_workflow_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let instr = body
        .get("instruction")
        .and_then(|v| v.as_str())
        .unwrap_or("Resume workflow per CTO guidance");
    let hid = body.get("hitl_id").and_then(|v| v.as_str());
    match rt.steering.steer_workflow(&id, instr, hid) {
        Ok(res) => Json(serde_json::to_value(res).unwrap_or(Value::Null)).into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn list_hitl_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(json!({ "items": rt.hitl.list() }))
}

async fn decide_hitl_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let state = match body
        .get("decision")
        .and_then(|v| v.as_str())
        .unwrap_or("approved")
    {
        "rejected" => TriageState::Rejected,
        "steered" => TriageState::Steered,
        _ => TriageState::Approved,
    };
    let note = body.get("note").and_then(|v| v.as_str());
    match rt.hitl.decide(&id, state, note) {
        Ok(item) => Json(serde_json::to_value(item).unwrap_or(Value::Null)).into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn list_traces_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(json!({
        "spans": rt.tracer.recent(50),
        "tasks": rt.a2a.router.store.list_recent(&rt.default_tenant.tenant_id, 15)
    }))
}

async fn roi_summary_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let roi = rt.roi.summary(&rt.default_tenant.tenant_id);
    let finops = rt.finops.snapshot(
        &rt.default_tenant.tenant_id,
        rt.default_tenant.quotas.monthly_budget_usd,
    );
    Json(json!({
        "total_value_usd": roi.total_value_usd,
        "total_llm_cost_usd": roi.total_llm_cost_usd,
        "total_hours_saved": roi.total_hours_saved,
        "net_roi_percent": roi.net_roi_percent,
        "events_count": roi.events_count,
        "by_agent": roi.by_agent,
        "finops": finops
    }))
}

async fn audit_recent_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let (valid, total) = rt.audit.verify_chain();
    Json(json!({
        "chain_valid": valid,
        "total_entries": total,
        "events": rt.audit.recent(&rt.default_tenant.tenant_id, 25),
        "vault_secrets": rt.vault.masked_inventory()
    }))
}

async fn audit_verify_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let (valid, total) = rt.audit.verify_chain();
    Json(json!({ "chain_valid": valid, "entries_verified": total }))
}

async fn mcp_tools_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(json!({ "tools": rt.mcp.list_tools() }))
}

async fn mcp_inspector_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(json!({
        "calls": rt.mcp.inspector.recent(30),
        "subscriptions": rt.mcp.subscriptions.active()
    }))
}

async fn mcp_configs_handler(headers: HeaderMap) -> Json<Value> {
    Json(generate_client_configs(
        &public_base_url(&headers),
        "agentmesh",
    ))
}

async fn voice_turn_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    let sid = body
        .get("sessionId")
        .and_then(|v| v.as_str())
        .unwrap_or("web-voice-1");
    let tr = body
        .get("transcript")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let barge = body
        .get("bargeInAfterChunks")
        .and_then(|v| v.as_u64())
        .map(|v| v as usize);
    match rt.voice.process_turn(&rt.default_tenant, sid, tr, barge) {
        Ok(res) => {
            rt.call_archive
                .record_turn(sid, "ACC-901", &res.transcript, &res.reply);
            Json(serde_json::to_value(res).unwrap_or(Value::Null)).into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn voice_calls_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(json!({ "calls": rt.call_archive.list(20) }))
}

async fn eval_run_handler(Json(body): Json<Value>) -> Json<Value> {
    let case = body
        .get("case_name")
        .and_then(|v| v.as_str())
        .unwrap_or("live-ui-eval");
    let output = body.get("output").and_then(|v| v.as_str()).unwrap_or("");
    let custom_keywords: Vec<String> = body
        .get("keywords")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(str::trim))
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect()
        })
        .unwrap_or_default();
    let kw_refs: Vec<&str> = if custom_keywords.is_empty() {
        vec!["ORD-1001", "Nova Retail"]
    } else {
        custom_keywords.iter().map(String::as_str).collect()
    };
    let rep = agentmesh_core::a2a::evals::evaluate_agent_output(case, output, &kw_refs, 10, 500);
    Json(serde_json::to_value(rep).unwrap_or(Value::Null))
}

pub fn openapi_spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "AgentMesh-RS Enterprise AI Fabric API",
            "version": agentmesh_core::VERSION,
            "description": "100% Pure-Rust A2A v1.0, MCP 2025-03-26, Full-Duplex Voice AI, Durable Workflows & Pluggable Enterprise Adapters"
        },
        "paths": {
            "/health": { "get": { "summary": "Liveness, readiness & feature inventory" } },
            "/metrics": { "get": { "summary": "Prometheus OpenMetrics telemetry" } },
            "/.well-known/agent-card.json": { "get": { "summary": "A2A v1.0 AgentCard discovery" } },
            "/a2a/jsonrpc": { "post": { "summary": "A2A message/send, message/stream (SSE), tasks/get, tasks/cancel" } },
            "/mcp": { "post": { "summary": "MCP 2025-03-26 Streamable HTTP endpoint (26 tools, 6 resources, 6 prompts)" } },
            "/ws/voice/{session_id}": { "get": { "summary": "Full-Duplex Voice AI WebSocket (VAD + Barge-In)" } },
            "/ws/events": { "get": { "summary": "Real-time Event Bus WebSocket stream" } },
            "/api/v1/workflows/start": { "post": { "summary": "Start Durable DAG workflow run" } },
            "/api/v1/workflows/{id}/steer": { "post": { "summary": "Inject operator steer & resume paused workflow" } },
            "/api/v1/hitl/{id}/decide": { "post": { "summary": "Approve, reject, or steer HITL triage item" } },
            "/api/v1/roi/summary": { "get": { "summary": "Cumulative Business ROI & FinOps ledger" } }
        }
    })
}
