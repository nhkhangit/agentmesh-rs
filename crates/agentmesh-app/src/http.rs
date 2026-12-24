//! Axum HTTP/REST/SSE/OpenAPI Server for AgentMesh-RS.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Instant;

use axum::{
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{header, HeaderMap, Method, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        Html, IntoResponse, Redirect, Response,
    },
    routing::{delete, get, post, put},
    Json, Router,
};
use futures_util::stream;
use serde::Deserialize;
use serde_json::{json, Value};
use tower_http::cors::CorsLayer;

use agentmesh_core::a2a::hitl::{HitlTriageItem, TriageState};
use agentmesh_core::adapters::diff::compute_json_diff;
use agentmesh_core::adapters::rag::KnowledgeDoc;
use agentmesh_core::governance::pii::redact_pii_and_secrets;
use agentmesh_core::mcp::{config_gen::generate_client_configs, policy::ChatbotProfile};
use agentmesh_core::runtime::AgentMeshRuntime;
use agentmesh_core::workspace::{
    answer_guide_question, build_wordpress_plugin_zip, format_vnd, render_preset_visual_svg,
    CatalogItem, ChatLogEntry, ChatReply, CustomHttpTool, FacebookConfig, LlmConfig,
    MediaAttachment, TelegramConfig, ZaloConfig,
};
use agentmesh_core::MeshError;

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
const EMBEDDED_SHOP_HTML: &str = include_str!("../assets/shop.html");
const EMBEDDED_START_HTML: &str = include_str!("../assets/start.html");
const EMBEDDED_DEV_HTML: &str = include_str!("../assets/dev.html");
const EMBEDDED_DOCS_HTML: &str = include_str!("../assets/docs.html");
const EMBEDDED_CHAT_HTML: &str = include_str!("../assets/chat.html");
const EMBEDDED_STYLES_CSS: &str = include_str!("../assets/styles.css");
const EMBEDDED_UI_JS: &str = include_str!("../assets/ui.js");
const EMBEDDED_APP_JS: &str = include_str!("../assets/app.js");
const EMBEDDED_SHOP_JS: &str = include_str!("../assets/shop.js");
const EMBEDDED_DEV_JS: &str = include_str!("../assets/dev.js");
const EMBEDDED_WIDGET_JS: &str = include_str!("../assets/widget.js");
const EMBEDDED_INSTALL_PS1: &str = include_str!("../../../scripts/install.ps1");
const EMBEDDED_INSTALL_SH: &str = include_str!("../../../scripts/install.sh");

fn javascript(script: &'static str) -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        script,
    )
}

pub fn build_app_router(rt: Arc<AgentMeshRuntime>) -> Router {
    build_app_router_with_ui(rt, EMBEDDED_SHOP_HTML)
}

#[derive(Deserialize)]
struct AppPage {
    view: Option<String>,
}

pub fn build_app_router_with_ui(rt: Arc<AgentMeshRuntime>, ui_html: &'static str) -> Router {
    Router::new()
        .route("/", get(|| async { Html(EMBEDDED_LANDING_HTML) }))
        .route(
            "/app",
            get(move |Query(page): Query<AppPage>| async move {
                // Bookmarks to the original control plane still open their selected view.
                match page.view.as_deref() {
                    Some(
                        "workspace" | "inbox" | "workflows" | "overview" | "mcp" | "a2a" | "voice"
                        | "adapters" | "traces" | "governance",
                    ) => Html(EMBEDDED_INDEX_HTML),
                    _ => Html(ui_html),
                }
            }),
        )
        .route("/app/", get(|| async { Redirect::permanent("../app") }))
        .route("/console", get(|| async { Html(EMBEDDED_INDEX_HTML) }))
        .route(
            "/console/",
            get(|| async { Redirect::permanent("../console") }),
        )
        .route("/start", get(|| async { Html(EMBEDDED_START_HTML) }))
        .route("/start/", get(|| async { Redirect::permanent("../start") }))
        .route("/dev", get(|| async { Html(EMBEDDED_DEV_HTML) }))
        .route("/dev/", get(|| async { Redirect::permanent("../dev") }))
        .route(
            "/mcp-studio",
            get(|| async { Redirect::permanent("./dev") }),
        )
        .route("/docs", get(|| async { Html(EMBEDDED_DOCS_HTML) }))
        .route("/docs/", get(|| async { Redirect::permanent("../docs") }))
        .route("/chat", get(|| async { Html(EMBEDDED_CHAT_HTML) }))
        .route("/chat/", get(|| async { Redirect::permanent("../chat") }))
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
            get(|| async { javascript(EMBEDDED_APP_JS) }),
        )
        .route(
            "/assets/shop.js",
            get(|| async { javascript(EMBEDDED_SHOP_JS) }),
        )
        .route(
            "/assets/dev.js",
            get(|| async { javascript(EMBEDDED_DEV_JS) }),
        )
        .route(
            "/assets/ui.js",
            get(|| async { javascript(EMBEDDED_UI_JS) }),
        )
        .route(
            "/widget.js",
            get(|| async {
                (
                    [
                        (
                            header::CONTENT_TYPE,
                            "application/javascript; charset=utf-8",
                        ),
                        (header::CACHE_CONTROL, "public, max-age=120"),
                    ],
                    EMBEDDED_WIDGET_JS,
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
        .route("/api/v1/chat", post(workspace_chat_handler))
        .route("/api/v1/guide-chat", post(guide_chat_handler))
        .route("/api/v1/workspace/catalog", get(list_catalog_handler))
        .route(
            "/api/v1/workspace/catalog/item",
            post(add_catalog_item_handler),
        )
        .route(
            "/api/v1/workspace/catalog/:sku/image",
            post(update_catalog_item_image_handler),
        )
        .route(
            "/api/v1/workspace/media/upload",
            post(upload_workspace_media_handler).layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
        )
        .route("/uploads/:file_id", get(serve_uploaded_media_handler))
        .route(
            "/api/v1/media/preset/:slug",
            get(serve_preset_visual_handler),
        )
        .route(
            "/api/v1/workspace/catalog/import-csv",
            post(import_csv_handler),
        )
        .route(
            "/api/v1/workspace/catalog/preset",
            post(load_preset_handler),
        )
        .route("/api/v1/workspace/sample.csv", get(sample_csv_handler))
        .route("/api/v1/workspace/qr.svg", get(qr_svg_handler))
        .route(
            "/downloads/agentmesh-wordpress-plugin.zip",
            get(wp_plugin_zip_handler),
        )
        .route(
            "/api/v1/integrations/zalo",
            get(get_zalo_config_handler).post(set_zalo_config_handler),
        )
        .route(
            "/api/v1/webhooks/zalo",
            get(zalo_webhook_verify_handler).post(zalo_webhook_event_handler),
        )
        .route(
            "/api/v1/integrations/telegram",
            get(get_telegram_config_handler).post(set_telegram_config_handler),
        )
        .route(
            "/api/v1/webhooks/telegram",
            get(telegram_webhook_verify_handler).post(telegram_webhook_event_handler),
        )
        .route(
            "/api/v1/integrations/facebook",
            get(get_facebook_config_handler).post(set_facebook_config_handler),
        )
        .route(
            "/api/v1/webhooks/facebook",
            get(facebook_webhook_verify_handler).post(facebook_webhook_event_handler),
        )
        .route(
            "/api/v1/workspace/profile",
            get(get_profile_handler).post(set_profile_handler),
        )
        .route(
            "/api/v1/workspace/catalog/:sku",
            put(update_catalog_item_handler).delete(delete_catalog_item_handler),
        )
        .route(
            "/api/v1/workspace/kb",
            get(list_kb_handler).post(add_kb_handler),
        )
        .route("/api/v1/workspace/kb/:doc_id", delete(delete_kb_handler))
        .route(
            "/api/v1/workspace/orders",
            get(list_orders_handler).post(create_order_handler),
        )
        .route("/api/v1/workspace/orders.csv", get(orders_csv_handler))
        .route("/api/v1/workspace/orders/:id", delete(delete_order_handler))
        .route(
            "/api/v1/workspace/orders/:id/status",
            post(update_order_status_handler),
        )
        .route("/api/v1/workspace/chat-logs", get(list_chat_logs_handler))
        .route(
            "/api/v1/workspace/simulate/:channel",
            post(simulate_channel_handler),
        )
        .route("/api/v1/auth/status", get(auth_status_handler))
        .route("/api/v1/auth/login", post(auth_login_handler))
        .route("/api/v1/auth/logout", post(auth_logout_handler))
        .route("/api/v1/auth/password", post(auth_password_handler))
        .route(
            "/api/v1/dev/apikeys",
            get(list_apikeys_handler).post(create_apikey_handler),
        )
        .route("/api/v1/dev/apikeys/:id", delete(delete_apikey_handler))
        .route("/api/v1/dev/ratelimit", get(ratelimit_stats_handler))
        .route(
            "/api/v1/custom-tools",
            get(list_custom_tools_handler).post(register_custom_tool_handler),
        )
        .route(
            "/api/v1/custom-tools/:name",
            delete(delete_custom_tool_handler),
        )
        .route(
            "/api/v1/llm/config",
            get(get_llm_config_handler).post(set_llm_config_handler),
        )
        .layer(middleware::from_fn_with_state(
            rt.clone(),
            admin_auth_middleware,
        ))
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
    if rt
        .rate_limiter
        .check_and_consume(&format!("mcp:{}", rt.default_tenant.tenant_id), 1)
        .is_err()
    {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "Rate limit exceeded for MCP endpoint" })),
        )
            .into_response();
    }
    let profile = match headers
        .get("x-mcp-profile")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("cto-admin")
    {
        "readonly-analyst" => ChatbotProfile::ReadonlyAnalyst,
        "ops-copilot" => ChatbotProfile::OpsCopilot,
        _ => ChatbotProfile::CtoAdmin,
    };

    let t0 = Instant::now();
    let called_tool =
        (body.get("method").and_then(Value::as_str) == Some("tools/call")).then(|| {
            body.pointer("/params/name")
                .and_then(Value::as_str)
                .unwrap_or("tools/call")
                .to_owned()
        });

    let out = rt.mcp.handle_payload(&rt.default_tenant, profile, body);
    let dur = t0.elapsed().as_millis().max(1) as u64;
    if let Some(tool_name) = called_tool {
        let is_err = out
            .as_ref()
            .and_then(|v| v.pointer("/result/isError"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        rt.audit.record(
            &rt.default_tenant.tenant_id,
            &format!("{profile:?}"),
            "mcp",
            "mcp.tools/call",
            &tool_name,
            if is_err { "error" } else { "ok" },
            0,
            dur,
        );
    }

    match out {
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
    let state = match body.get("decision").and_then(Value::as_str) {
        Some("approved") => TriageState::Approved,
        Some("rejected") => TriageState::Rejected,
        Some("steered") => TriageState::Steered,
        _ => return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "An explicit approval, rejection or steering decision is required" })),
        ).into_response(),
    };
    let note = body.get("note").and_then(Value::as_str);
    let mut item = match rt.hitl.decide(&id, state, note) {
        Ok(item) => item,
        Err(error) => {
            let status = match error {
                MeshError::NotFound(_) => StatusCode::NOT_FOUND,
                MeshError::Validation(_) => StatusCode::CONFLICT,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            return (status, Json(json!({ "error": error.to_string() }))).into_response();
        }
    };
    rt.audit.record(
        &rt.default_tenant.tenant_id,
        "admin",
        "owner",
        "hitl.decide",
        &id,
        &format!("{state:?}"),
        0,
        1,
    );
    if state == TriageState::Approved {
        let result = run_approved_action(&rt, &item).await;
        item = match rt.hitl.record_action_result(&id, result) {
            Ok(saved) => saved,
            Err(_) => return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "Decision recorded but action outcome could not be saved" })),
            )
                .into_response(),
        };
    }
    Json(item).into_response()
}

async fn run_approved_action(rt: &AgentMeshRuntime, item: &HitlTriageItem) -> String {
    let recipient = item.recipient_id.as_str();
    if recipient == "simulator-user" {
        return "Đã duyệt trong chế độ chạy thử".into();
    }
    if item.diff_preview["tool"] == item.target_adapter {
        let Some(tool) = rt.workspace.get_custom_tool(&item.target_adapter) else {
            return "Công cụ đã bị xóa".into();
        };
        if item.diff_preview["method"] != tool.method
            || item.diff_preview["url_template"] != tool.url_template
        {
            return "Cấu hình công cụ đã thay đổi. Cần tạo yêu cầu mới.".into();
        }
        return match rt
            .workspace
            .execute_custom_tool(&tool, &item.diff_preview["arguments"])
            .await
        {
            Ok(response) => format!("{} trả về HTTP {}", tool.name, response["status"]),
            Err(_) => format!("Lỗi khi gọi {}", tool.name),
        };
    }
    if recipient.is_empty() {
        return "Đã ghi nhận duyệt nội bộ".into();
    }
    let reply = item
        .reviewer_note
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| format!("Quản lý shop đã duyệt yêu cầu của bạn: {s}"))
        .unwrap_or_else(|| "Quản lý shop đã đồng ý duyệt yêu cầu của bạn ạ!".into());
    let delivery = match item.channel.as_str() {
        "zalo_oa" => {
            rt.workspace
                .send_zalo_oa_reply(recipient, &reply, None)
                .await
        }
        "facebook_messenger" => {
            rt.workspace
                .send_facebook_reply(recipient, &reply, None, None, None)
                .await
        }
        "telegram" => match recipient.parse() {
            Ok(id) => rt.workspace.send_telegram_reply(id, &reply, None).await,
            Err(_) => return "Mã người nhận Telegram không hợp lệ".into(),
        },
        _ => return "Đã ghi nhận duyệt nội bộ".into(),
    };
    match delivery {
        Ok(response) if response["delivered"] == true => "Đã gửi phản hồi".into(),
        Ok(response) if response["mode"] == "dry_run_no_token" => {
            "Chưa gửi phản hồi vì thiếu token".into()
        }
        Ok(response) if response["mode"] == "auto_reply_disabled" => {
            "Đã tắt trả lời tự động".into()
        }
        _ => "Gửi phản hồi thất bại".into(),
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

async fn workspace_chat_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Json<Value> {
    let raw_msg = body
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let customer_image = body
        .get("image_url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let base = public_base_url(&headers);
    let out = run_workspace_chat(&rt, raw_msg, "workspace.chat", &base, customer_image).await;
    Json(serde_json::to_value(out).unwrap_or(Value::Null))
}

fn resolve_media_url(base: &str, raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || t.starts_with("http://") || t.starts_with("https://") {
        return t.to_string();
    }
    let clean_base = base.trim_end_matches('/');
    let clean_path = t.trim_start_matches('.');
    let with_slash = if clean_path.starts_with('/') {
        clean_path.to_string()
    } else {
        format!("/{clean_path}")
    };
    if clean_base.is_empty() {
        with_slash
    } else {
        format!("{clean_base}{with_slash}")
    }
}

fn truncate_clean(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        return s.to_string();
    }
    let slice: String = chars[..max_chars].iter().collect();
    // Avoid slicing mid-token (e.g. inside "[REDACTED_PHONE]") or mid-word
    let safe = if let Some(open_br) = slice.rfind('[') {
        if !slice[open_br..].contains(']') {
            slice[..open_br].trim_end()
        } else {
            slice
                .rsplit_once(char::is_whitespace)
                .map(|(a, _)| a.trim_end())
                .unwrap_or(slice.trim_end())
        }
    } else {
        slice
            .rsplit_once(char::is_whitespace)
            .map(|(a, _)| a.trim_end())
            .unwrap_or(slice.trim_end())
    };
    let base = if safe.is_empty() {
        slice.trim_end()
    } else {
        safe
    };
    format!("{base}…")
}

fn should_trigger_hitl(clean_msg: &str) -> bool {
    let folded = agentmesh_core::adapters::rag::fold_vietnamese(clean_msg);
    let has = |phrases: &[&str]| phrases.iter().any(|phrase| folded.contains(phrase));
    let asks_policy = has(&[
        "chinh sach",
        "quy dinh",
        "the nao",
        "ra sao",
        "refund policy",
    ]);
    let asks_for_action = has(&[
        "xin ",
        "yeu cau",
        "cho em",
        "cho minh",
        "cho anh",
        "cho chi",
        "muon hoan tien",
        "duoc khong",
        "duoc ko",
        "request refund",
        "refund request",
    ]);
    if asks_policy && !asks_for_action {
        return false;
    }

    if has(&[
        "xin hoan tien",
        "yeu cau hoan tien",
        "muon hoan tien",
        "hoan tien cho",
        "boi thuong",
        "den bu",
        "refund request",
        "request refund",
    ]) {
        return true;
    }

    if !has(&["giam ", "chiet khau", "discount"]) {
        return false;
    }

    // Keep spaces between order quantities and percentages from joining their digits.
    for (pos, _) in folded.match_indices('%') {
        let number = folded[..pos]
            .trim_end()
            .rsplit(|c: char| !c.is_ascii_digit() && c != '.' && c != ',')
            .next()
            .unwrap_or_default()
            .trim_start_matches([',', '.'])
            .replace(',', ".");
        if number.parse::<f64>().is_ok_and(|percent| percent > 10.0) {
            return true;
        }
    }
    false
}

async fn run_workspace_chat(
    rt: &Arc<AgentMeshRuntime>,
    raw_msg: &str,
    channel: &str,
    public_base: &str,
    customer_image_url: Option<&str>,
) -> ChatReply {
    run_workspace_chat_ctx(rt, raw_msg, channel, public_base, customer_image_url, "").await
}

async fn run_workspace_chat_ctx(
    rt: &Arc<AgentMeshRuntime>,
    raw_msg: &str,
    channel: &str,
    public_base: &str,
    customer_image_url: Option<&str>,
    recipient_id: &str,
) -> ChatReply {
    let t0 = Instant::now();
    let _ = rt
        .rate_limiter
        .check_and_consume(&format!("chat:{channel}"), 1);
    let pii = redact_pii_and_secrets(raw_msg);
    let clean_msg = &pii.sanitized;

    let mut matched_products = rt.workspace.search_catalog(clean_msg, 3);
    if matched_products.is_empty() && clean_msg.len() <= 24 {
        matched_products = rt.workspace.list_catalog().into_iter().take(2).collect();
    }
    let rag_hits = rt.rag.query(
        &rt.default_tenant.tenant_id,
        "research_analyst",
        clean_msg,
        2,
    );
    let matched_policies: Vec<String> = rag_hits
        .iter()
        .map(|h| format!("{} — {}", h.title, h.snippet))
        .collect();

    let needs_approval = should_trigger_hitl(clean_msg);

    let hitl_created = if needs_approval {
        let item = rt.hitl.submit_with_context(
            &rt.default_tenant.tenant_id,
            &format!(
                "Khách xin giảm giá / hoàn tiền: {}",
                truncate_clean(clean_msg, 84)
            ),
            "Trợ lý CSKH Shop",
            "workspace.chat",
            "P1",
            json!({
                "tin_nhan_khach_da_che_sdt": clean_msg,
                "kenh": channel,
                "san_pham_lien_quan": matched_products.iter().map(|p| p.sku.clone()).collect::<Vec<_>>()
            }),
            channel,
            recipient_id,
        );
        Some(item.item_id)
    } else {
        None
    };

    let profile = rt.workspace.get_profile();
    let catalog_ctx = if matched_products.is_empty() {
        "Không có sản phẩm trùng khớp trực tiếp.".into()
    } else {
        matched_products
            .iter()
            .map(|p| {
                format!(
                    "• [{}] {} — Giá: {} (Còn {} sản phẩm). {}",
                    p.sku,
                    p.name,
                    format_vnd(p.price_vnd),
                    p.stock,
                    p.notes
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let policy_ctx = if matched_policies.is_empty() {
        "Chưa có chính sách phù hợp.".into()
    } else {
        matched_policies.join("\n")
    };

    let sys_prompt = format!(
        "Bạn là Trợ lý CSKH & Bán hàng thân thiện của {}. Chỉ trả lời dựa trên Danh mục sản phẩm và Quy định được cung cấp bên dưới. Nếu yêu cầu có hoàn tiền/giảm giá, nói rõ đã chuyển Quản lý duyệt. Trả lời tự nhiên, lịch sự bằng tiếng Việt (hoặc theo ngôn ngữ khách hỏi).",
        profile.shop_name
    );
    let user_prompt = format!(
        "Câu hỏi khách (đã ẩn PII): {clean_msg}\n\nSản phẩm phù hợp:\n{catalog_ctx}\n\nQuy định/FAQ:\n{policy_ctx}"
    );

    let (reply, mode) = if let Some((llm_text, llm_mode)) =
        rt.workspace.call_byok_llm(&sys_prompt, &user_prompt).await
    {
        (llm_text, llm_mode)
    } else {
        let mut parts = Vec::new();
        if !matched_products.is_empty() {
            let cta_line = match channel {
                "zalo_oa" | "facebook_messenger" | "telegram" => {
                    "👉 Nhắn lại Tên sản phẩm + Số lượng + SĐT của bạn, shop sẽ liên hệ chốt đơn ngay nhé!"
                }
                _ => {
                    "👉 Bấm nút \"Đặt mua / Tư vấn ngay\" bên dưới nếu bạn muốn giữ hàng và để lại SĐT để shop gọi chốt đơn nhé!"
                }
            };
            parts.push(format!(
                "Dạ chào bạn! {} gửi bạn thông tin sản phẩm phù hợp ạ:\n{catalog_ctx}\n\n{cta_line}",
                profile.shop_name
            ));
        }
        if !rag_hits.is_empty() {
            parts.push(format!(
                "Quy định của {} ({}): {}",
                profile.shop_name, rag_hits[0].title, rag_hits[0].snippet
            ));
        }
        if customer_image_url.is_some() {
            parts.push(
                "Hình ảnh bạn gửi: Shop đã nhận rõ hình ảnh bạn đính kèm để đối chiếu mẫu/size và hỗ trợ bạn ngay ạ!"
                    .into(),
            );
        }
        if let Some(ref hid) = hitl_created {
            parts.push(format!(
                "Lưu ý: Yêu cầu giảm giá / hoàn tiền của bạn đã được chuyển sang Chủ shop xác nhận duyệt (mã {}) để đảm bảo đúng quy trình ạ.",
                hid
            ));
        }
        if pii.redactions > 0 {
            parts.push(format!(
                "Bảo mật: Hệ thống đã tự động che {} thông tin cá nhân (SĐT/Email) trước khi lưu nhật ký.",
                pii.redactions
            ));
        }
        if parts.is_empty() {
            parts.push(format!(
                "Dạ chào bạn! {} đã nhận được tin nhắn ạ. Bạn có thể hỏi tên món cụ thể, hoặc gõ \"menu / bảng giá\" hay gọi trực tiếp hotline {} để được hỗ trợ ngay nhé!",
                profile.shop_name, profile.hotline
            ));
        }
        (parts.join("\n\n"), "builtin-fast".into())
    };

    let mut attachments: Vec<MediaAttachment> = Vec::new();
    let mut seen_urls = std::collections::HashSet::new();
    for p in &matched_products {
        if !p.image_url.trim().is_empty() {
            let abs = resolve_media_url(public_base, &p.image_url);
            if seen_urls.insert(abs.clone()) {
                attachments.push(MediaAttachment {
                    title: p.name.clone(),
                    url: abs,
                    caption: format!("{} · {} (Còn {})", p.sku, format_vnd(p.price_vnd), p.stock),
                    kind: "product".into(),
                });
            }
        }
    }
    for hit in &rag_hits {
        if !hit.image_url.trim().is_empty() {
            let abs = resolve_media_url(public_base, &hit.image_url);
            if seen_urls.insert(abs.clone()) {
                attachments.push(MediaAttachment {
                    title: hit.title.clone(),
                    url: abs,
                    caption: hit.snippet.clone(),
                    kind: "policy".into(),
                });
            }
        }
    }

    let latency_ms = t0.elapsed().as_millis().max(1) as u64;
    let logged_msg = if let Some(img) = customer_image_url {
        format!("{clean_msg} [Kèm ảnh: {img}]")
    } else {
        clean_msg.to_string()
    };
    rt.workspace.record_chat_log(ChatLogEntry {
        log_id: agentmesh_core::kernel::trace::new_id("LOG"),
        created_at: String::new(),
        message_redacted: logged_msg,
        reply_preview: reply.chars().take(300).collect(),
        matched_skus: matched_products.iter().map(|p| p.sku.clone()).collect(),
        pii_redacted: pii.redactions,
        hitl_created: hitl_created.clone(),
        latency_ms,
        channel: channel.to_string(),
    });
    rt.roi.record(
        &rt.default_tenant.tenant_id,
        "WorkspaceChat",
        45.0,
        0.001,
        0.4,
        "customer_chat",
    );
    rt.audit.record(
        &rt.default_tenant.tenant_id,
        "WorkspaceChat",
        "customer",
        channel,
        "catalog+rag",
        "ok",
        pii.redactions,
        latency_ms,
    );

    ChatReply {
        reply,
        mode,
        pii_redacted: pii.redactions,
        matched_products,
        matched_policies,
        hitl_created,
        latency_ms,
        attachments,
    }
}

async fn list_catalog_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let items = rt.workspace.list_catalog();
    Json(json!({ "items": items, "count": items.len() }))
}

#[derive(Debug, Deserialize)]
struct QrQuery {
    url: Option<String>,
}

async fn guide_chat_handler(headers: HeaderMap, Json(body): Json<Value>) -> Json<Value> {
    let msg = body.get("message").and_then(|v| v.as_str()).unwrap_or("");
    let base = public_base_url(&headers);
    Json(answer_guide_question(msg, &base))
}

async fn add_catalog_item_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if name.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "name is required" })),
        )
            .into_response();
    }
    let price_vnd = body
        .get("price_vnd")
        .and_then(|v| {
            v.as_u64().or_else(|| {
                v.as_str().map(|s| {
                    s.chars()
                        .filter(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .parse::<u64>()
                        .unwrap_or(0)
                })
            })
        })
        .unwrap_or(0);
    let stock = body.get("stock").and_then(|v| v.as_u64()).unwrap_or(20) as u32;
    let item = CatalogItem {
        sku: body
            .get("sku")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        name: name.to_string(),
        price_vnd,
        stock,
        category: body
            .get("category")
            .and_then(|v| v.as_str())
            .unwrap_or("Sản phẩm")
            .to_string(),
        notes: body
            .get("notes")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        image_url: body
            .get("image_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    };
    let saved = rt.workspace.add_single_item(item);
    let items = rt.workspace.list_catalog();
    Json(json!({ "item": saved, "items": items, "count": items.len() })).into_response()
}

async fn update_catalog_item_image_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(sku): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let image_url = body
        .get("image_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    match rt.workspace.update_catalog_item_image(&sku, image_url) {
        Some(item) => {
            let items = rt.workspace.list_catalog();
            Json(json!({ "item": item, "items": items, "count": items.len() })).into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("SKU '{sku}' not found") })),
        )
            .into_response(),
    }
}

async fn upload_workspace_media_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    let filename = body
        .get("filename")
        .and_then(|v| v.as_str())
        .unwrap_or("upload.png");
    let content_type = body
        .get("content_type")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let data_base64 = body
        .get("data_base64")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    match rt
        .workspace
        .save_uploaded_media_base64(filename, content_type, data_base64)
    {
        Ok((file_id, mime, size_bytes)) => Json(json!({
            "file_id": file_id,
            "url": format!("./uploads/{file_id}"),
            "path": format!("/uploads/{file_id}"),
            "content_type": mime,
            "size_bytes": size_bytes,
        }))
        .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn serve_uploaded_media_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(file_id): Path<String>,
) -> Response {
    match rt.workspace.get_uploaded_media(&file_id) {
        Some((mime, bytes)) => (
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "public, max-age=604800".to_string()),
                (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".to_string()),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
                (
                    header::CONTENT_SECURITY_POLICY,
                    "default-src 'none'; style-src 'unsafe-inline'; sandbox".to_string(),
                ),
            ],
            bytes,
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "Image not found").into_response(),
    }
}

async fn serve_preset_visual_handler(Path(slug): Path<String>) -> Response {
    match render_preset_visual_svg(&slug) {
        Some(svg) => (
            [
                (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
                (header::CACHE_CONTROL, "public, max-age=86400"),
                (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
            ],
            svg,
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "Visual asset not found").into_response(),
    }
}

async fn sample_csv_handler() -> Response {
    let csv = concat!(
        "\u{FEFF}sku,name,price_vnd,stock,category,notes,image_url\n",
        "AO-SO-MI,Áo Sơ Mi Oxford Trắng Chống Nhăn,349000,25,Áo Nam,Đủ size S-XL. Mặc đi làm thoáng mát.,/api/v1/media/preset/polo-01.svg\n",
        "GIAY-SNEAKER,Giày Thể Thao Vải Thoáng Khí,590000,18,Giày Dép,Đế êm nhẹ size 38-43.,/api/v1/media/preset/jean-02.svg\n",
        "TUI-TOTE,Túi Tote Canvas Đựng Laptop 14 inch,185000,40,Phụ kiện,Chống thấm nhẹ nhiều ngăn.,/api/v1/media/preset/vay-03.svg\n"
    );
    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"bang-gia-mau-agentmesh.csv\"",
            ),
        ],
        csv,
    )
        .into_response()
}

async fn qr_svg_handler(headers: HeaderMap, Query(q): Query<QrQuery>) -> Response {
    let base = public_base_url(&headers);
    let default_target = format!("{base}/chat");
    let raw = q.url.unwrap_or(default_target.clone());
    let target = raw.trim();
    let allowed = target.starts_with(&base)
        || target.starts_with("https://agentmesh.geometal.store")
        || target.starts_with("https://geometal.store")
        || target.starts_with("https://zalo.me/")
        || target.starts_with("https://t.me/")
        || target.starts_with("https://m.me/");
    if !allowed {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "QR target URL domain is not allowed" })),
        )
            .into_response();
    }
    match qrcode::QrCode::new(target.as_bytes()) {
        Ok(code) => {
            let svg = code
                .render::<qrcode::render::svg::Color>()
                .min_dimensions(180, 180)
                .dark_color(qrcode::render::svg::Color("#0f172a"))
                .light_color(qrcode::render::svg::Color("#ffffff"))
                .build();
            (
                [(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")],
                svg,
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": format!("QR generation failed: {e}") })),
        )
            .into_response(),
    }
}

async fn import_csv_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    let csv = body.get("csv").and_then(|v| v.as_str()).unwrap_or("");
    match rt.workspace.import_csv(csv) {
        Ok(imported) => {
            let items = rt.workspace.list_catalog();
            Json(json!({ "imported": imported, "items": items, "count": items.len() }))
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn load_preset_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let preset = body
        .get("preset")
        .and_then(|v| v.as_str())
        .unwrap_or("fashion_shop");
    let (items, docs) = rt
        .workspace
        .load_preset(preset, &rt.default_tenant.tenant_id);
    rt.rag
        .replace_tenant_docs(&rt.default_tenant.tenant_id, docs.clone());
    Json(json!({
        "preset": preset,
        "catalog_count": items.len(),
        "kb_count": docs.len(),
        "items": items
    }))
}

async fn list_kb_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let docs = rt.rag.list_docs(&rt.default_tenant.tenant_id);
    Json(json!({ "docs": docs, "count": docs.len() }))
}

async fn add_kb_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    let title = body
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let content = body
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if title.is_empty() || content.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "title and content are required" })),
        )
            .into_response();
    }
    let image_url = body
        .get("image_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let doc = KnowledgeDoc {
        doc_id: agentmesh_core::kernel::trace::new_id("KB"),
        title: title.to_string(),
        tenant_id: rt.default_tenant.tenant_id.clone(),
        allowed_roles: vec![
            "research_analyst".into(),
            "support_agent".into(),
            "admin".into(),
        ],
        source_uri: "kb://workspace/custom.md".into(),
        content: content.to_string(),
        image_url,
    };
    rt.rag.ingest(doc);
    let docs = rt.rag.list_docs(&rt.default_tenant.tenant_id);
    rt.workspace.save_kb_docs(&docs);
    Json(json!({ "docs": docs, "count": docs.len() })).into_response()
}

async fn list_custom_tools_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let tools = rt.workspace.list_custom_tools();
    Json(json!({ "tools": tools, "count": tools.len() }))
}

async fn register_custom_tool_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(tool): Json<CustomHttpTool>,
) -> Response {
    match rt.workspace.register_custom_tool(tool) {
        Ok(saved) => Json(json!({
            "tool": saved,
            "total_mcp_tools": rt.mcp.list_tools().len()
        }))
        .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn delete_custom_tool_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(name): Path<String>,
) -> Response {
    if rt.workspace.delete_custom_tool(&name) {
        Json(json!({ "deleted": name, "total_mcp_tools": rt.mcp.list_tools().len() }))
            .into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Custom tool '{name}' not found") })),
        )
            .into_response()
    }
}

async fn get_llm_config_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(serde_json::to_value(rt.workspace.get_llm_public()).unwrap_or(Value::Null))
}

async fn get_profile_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(serde_json::to_value(rt.workspace.get_profile()).unwrap_or(Value::Null))
}

async fn set_profile_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    Json(serde_json::to_value(rt.workspace.patch_profile(&body)).unwrap_or(Value::Null))
}

async fn delete_catalog_item_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(sku): Path<String>,
) -> Response {
    if rt.workspace.delete_catalog_item(&sku) {
        let items = rt.workspace.list_catalog();
        Json(json!({ "deleted": sku, "items": items, "count": items.len() })).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("SKU '{sku}' not found") })),
        )
            .into_response()
    }
}

async fn delete_kb_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(doc_id): Path<String>,
) -> Response {
    if rt.rag.delete_doc(&rt.default_tenant.tenant_id, &doc_id) {
        let docs = rt.rag.list_docs(&rt.default_tenant.tenant_id);
        rt.workspace.save_kb_docs(&docs);
        Json(json!({ "deleted": doc_id, "docs": docs, "count": docs.len() })).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Doc '{doc_id}' not found") })),
        )
            .into_response()
    }
}

async fn list_orders_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let orders = rt.workspace.list_orders();
    let pending = orders.iter().filter(|o| o.status == "moi").count();
    Json(json!({ "orders": orders, "count": orders.len(), "pending_count": pending }))
}

async fn create_order_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    let customer_name = body
        .get("customer_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let phone = body
        .get("phone")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let sku = body
        .get("sku")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if customer_name.is_empty() || phone.len() < 6 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Vui lòng nhập Tên và Số điện thoại / Zalo hợp lệ" })),
        )
            .into_response();
    }
    let raw_qty = body.get("quantity");
    let qty_u64 = match raw_qty {
        None | Some(Value::Null) => 1u64,
        Some(v) => match v.as_u64() {
            Some(n) if (1..=999).contains(&n) => n,
            _ => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Số lượng đặt hàng phải từ 1 đến 999" })),
                )
                    .into_response();
            }
        },
    };
    let qty = qty_u64 as u32;
    let note = body.get("note").and_then(|v| v.as_str()).unwrap_or("");
    let order = rt
        .workspace
        .create_order(customer_name, phone, sku, qty, note);
    Json(json!({ "order": order })).into_response()
}

async fn update_order_status_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(order_id): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let status = body
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("da_goi");
    match rt.workspace.update_order_status(&order_id, status) {
        Some(order) => Json(json!({ "order": order })).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Order '{order_id}' not found") })),
        )
            .into_response(),
    }
}

async fn list_chat_logs_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let logs = rt.workspace.list_chat_logs(30);
    Json(json!({ "logs": logs, "count": logs.len() }))
}

async fn set_llm_config_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(cfg): Json<LlmConfig>,
) -> Json<Value> {
    Json(serde_json::to_value(rt.workspace.set_llm_config(cfg)).unwrap_or(Value::Null))
}

async fn wp_plugin_zip_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
) -> Response {
    let base = public_base_url(&headers);
    let profile = rt.workspace.get_profile();
    let bytes = build_wordpress_plugin_zip(&base, &profile.shop_name);
    (
        [
            (header::CONTENT_TYPE, "application/zip"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"agentmesh-chat-wordpress.zip\"",
            ),
        ],
        bytes,
    )
        .into_response()
}

async fn get_zalo_config_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
) -> Json<Value> {
    let pub_cfg = rt.workspace.get_zalo_public();
    let base = public_base_url(&headers);
    Json(json!({
        "config": pub_cfg,
        "webhook_url": format!("{base}/api/v1/webhooks/zalo"),
        "chat_url": format!("{base}/chat"),
    }))
}

async fn set_zalo_config_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    Json(cfg): Json<ZaloConfig>,
) -> Json<Value> {
    let pub_cfg = rt.workspace.set_zalo_config(cfg);
    let base = public_base_url(&headers);
    Json(json!({
        "config": pub_cfg,
        "webhook_url": format!("{base}/api/v1/webhooks/zalo"),
    }))
}

async fn zalo_webhook_verify_handler(headers: HeaderMap) -> Json<Value> {
    let base = public_base_url(&headers);
    Json(json!({
        "status": "ok",
        "channel": "zalo_oa",
        "webhook_url": format!("{base}/api/v1/webhooks/zalo"),
        "supported_events": ["user_send_text"]
    }))
}

async fn zalo_webhook_event_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    raw_body: String,
) -> Response {
    let payload: Value = match serde_json::from_str(&raw_body) {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("Invalid Zalo webhook JSON: {e}") })),
            )
                .into_response()
        }
    };
    let app_id = payload.get("app_id").and_then(|v| v.as_str()).unwrap_or("");
    let timestamp = payload
        .get("timestamp")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let sig_hdr = headers
        .get("x-zevent-signature")
        .and_then(|v| v.to_str().ok());
    if !rt
        .workspace
        .verify_zalo_signature(app_id, &raw_body, timestamp, sig_hdr)
    {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Invalid Zalo X-ZEvent-Signature" })),
        )
            .into_response();
    }

    let event_name = payload
        .get("event_name")
        .and_then(|v| v.as_str())
        .unwrap_or("user_send_text");
    let sender_id = payload["sender"]["id"].as_str().unwrap_or("");
    let text = payload["message"]["text"]
        .as_str()
        .or_else(|| payload["text"].as_str())
        .unwrap_or("")
        .trim();
    if text.is_empty() {
        return Json(json!({
            "ok": true,
            "event": event_name,
            "ignored": "no_text_message"
        }))
        .into_response();
    }

    let base = public_base_url(&headers);
    let chat_reply = run_workspace_chat_ctx(&rt, text, "zalo_oa", &base, None, sender_id).await;
    let first_img = chat_reply.attachments.first().map(|a| a.url.as_str());
    let delivery = rt
        .workspace
        .send_zalo_oa_reply(sender_id, &chat_reply.reply, first_img)
        .await
        .unwrap_or_else(|e| json!({ "delivered": false, "error": e }));

    Json(json!({
        "ok": true,
        "event": event_name,
        "sender_id": sender_id,
        "reply": chat_reply.reply,
        "matched_products": chat_reply.matched_products,
        "attachments": chat_reply.attachments,
        "hitl_created": chat_reply.hitl_created,
        "pii_redacted": chat_reply.pii_redacted,
        "zalo_delivery": delivery
    }))
    .into_response()
}

async fn get_telegram_config_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
) -> Json<Value> {
    let base = public_base_url(&headers);
    Json(json!({
        "config": rt.workspace.get_telegram_public(),
        "webhook_url": format!("{base}/api/v1/webhooks/telegram"),
    }))
}

async fn set_telegram_config_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    Json(cfg): Json<TelegramConfig>,
) -> Json<Value> {
    let has_new_tok = cfg
        .bot_token
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let pub_cfg = rt.workspace.set_telegram_config(cfg);
    let base = public_base_url(&headers);
    let webhook_url = format!("{base}/api/v1/webhooks/telegram");
    let webhook_reg = if has_new_tok {
        rt.workspace
            .register_telegram_webhook(&webhook_url)
            .await
            .unwrap_or_else(|e| json!({ "registered": false, "error": e }))
    } else {
        json!({ "registered": false, "mode": "skipped" })
    };
    Json(json!({
        "config": pub_cfg,
        "webhook_url": webhook_url,
        "webhook_registration": webhook_reg,
    }))
}

async fn telegram_webhook_verify_handler(headers: HeaderMap) -> Json<Value> {
    let base = public_base_url(&headers);
    Json(json!({
        "status": "ok",
        "channel": "telegram",
        "webhook_url": format!("{base}/api/v1/webhooks/telegram"),
    }))
}

async fn telegram_webhook_event_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let sec_hdr = headers
        .get("x-telegram-bot-api-secret-token")
        .and_then(|v| v.to_str().ok());
    if !rt.workspace.verify_telegram_secret(sec_hdr) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Invalid X-Telegram-Bot-Api-Secret-Token" })),
        )
            .into_response();
    }

    let msg = payload
        .get("message")
        .or_else(|| payload.get("edited_message"))
        .cloned()
        .unwrap_or(Value::Null);
    let chat_id = msg["chat"]["id"].as_i64().unwrap_or(0);
    let text = msg["text"].as_str().unwrap_or("").trim();
    if text.is_empty() {
        return Json(json!({ "ok": true, "ignored": "no_text" })).into_response();
    }

    let base = public_base_url(&headers);
    let query_text = if text == "/start" { "menu" } else { text };
    let cid_str = chat_id.to_string();
    let chat_reply =
        run_workspace_chat_ctx(&rt, query_text, "telegram", &base, None, &cid_str).await;
    let first_img = chat_reply.attachments.first().map(|a| a.url.as_str());
    let delivery = rt
        .workspace
        .send_telegram_reply(chat_id, &chat_reply.reply, first_img)
        .await
        .unwrap_or_else(|e| json!({ "delivered": false, "error": e }));

    Json(json!({
        "ok": true,
        "chat_id": chat_id,
        "reply": chat_reply.reply,
        "matched_products": chat_reply.matched_products,
        "attachments": chat_reply.attachments,
        "hitl_created": chat_reply.hitl_created,
        "pii_redacted": chat_reply.pii_redacted,
        "telegram_delivery": delivery,
    }))
    .into_response()
}

async fn get_facebook_config_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
) -> Json<Value> {
    let base = public_base_url(&headers);
    Json(json!({
        "config": rt.workspace.get_facebook_public(),
        "webhook_url": format!("{base}/api/v1/webhooks/facebook"),
    }))
}

async fn set_facebook_config_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    Json(cfg): Json<FacebookConfig>,
) -> Json<Value> {
    let pub_cfg = rt.workspace.set_facebook_config(cfg);
    let base = public_base_url(&headers);
    Json(json!({
        "config": pub_cfg,
        "webhook_url": format!("{base}/api/v1/webhooks/facebook"),
    }))
}

async fn facebook_webhook_verify_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(mode) = q.get("hub.mode") {
        let token = q.get("hub.verify_token").map(String::as_str).unwrap_or("");
        let challenge = q.get("hub.challenge").map(String::as_str).unwrap_or("");
        if mode == "subscribe" && rt.workspace.verify_facebook_hub_token(token) {
            return (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
                challenge.to_string(),
            )
                .into_response();
        }
        return (StatusCode::FORBIDDEN, "Invalid hub.verify_token").into_response();
    }
    let base = public_base_url(&headers);
    Json(json!({
        "status": "ok",
        "channel": "facebook_messenger",
        "webhook_url": format!("{base}/api/v1/webhooks/facebook"),
    }))
    .into_response()
}

async fn facebook_webhook_event_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    raw_body: String,
) -> Response {
    let sig_hdr = headers
        .get("x-hub-signature-256")
        .and_then(|v| v.to_str().ok());
    if !rt.workspace.verify_facebook_signature(&raw_body, sig_hdr) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "Invalid X-Hub-Signature-256" })),
        )
            .into_response();
    }

    let payload: Value = match serde_json::from_str(&raw_body) {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("Invalid Messenger webhook JSON: {e}") })),
            )
                .into_response()
        }
    };

    let event = &payload["entry"][0]["messaging"][0];
    let is_echo = event["message"]["is_echo"].as_bool().unwrap_or(false);
    let psid = event["sender"]["id"].as_str().unwrap_or("");
    let text = event["message"]["text"]
        .as_str()
        .or_else(|| payload["text"].as_str())
        .unwrap_or("")
        .trim();

    if is_echo || text.is_empty() {
        return Json(json!({ "ok": true, "ignored": "echo_or_empty" })).into_response();
    }

    let base = public_base_url(&headers);
    let chat_reply =
        run_workspace_chat_ctx(&rt, text, "facebook_messenger", &base, None, psid).await;
    let first_att = chat_reply.attachments.first();
    let delivery = rt
        .workspace
        .send_facebook_reply(
            psid,
            &chat_reply.reply,
            first_att.map(|a| a.url.as_str()),
            first_att.map(|a| a.title.as_str()),
            first_att.map(|a| a.caption.as_str()),
        )
        .await
        .unwrap_or_else(|e| json!({ "delivered": false, "error": e }));

    Json(json!({
        "ok": true,
        "sender_psid": psid,
        "reply": chat_reply.reply,
        "matched_products": chat_reply.matched_products,
        "attachments": chat_reply.attachments,
        "hitl_created": chat_reply.hitl_created,
        "pii_redacted": chat_reply.pii_redacted,
        "facebook_delivery": delivery,
    }))
    .into_response()
}

async fn update_catalog_item_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(sku): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    match rt.workspace.update_catalog_item(&sku, &body) {
        Some(item) => {
            let items = rt.workspace.list_catalog();
            Json(json!({ "item": item, "items": items, "count": items.len() })).into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("SKU '{sku}' not found") })),
        )
            .into_response(),
    }
}

async fn delete_order_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(order_id): Path<String>,
) -> Response {
    if rt.workspace.delete_order(&order_id) {
        Json(json!({ "deleted": order_id, "orders": rt.workspace.list_orders() })).into_response()
    } else {
        (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Order '{order_id}' not found") })),
        )
            .into_response()
    }
}

async fn orders_csv_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Response {
    let csv = rt.workspace.orders_csv();
    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"don-hang-shop.csv\"",
            ),
        ],
        csv,
    )
        .into_response()
}

async fn simulate_channel_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
    Path(channel): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let norm = match channel.as_str() {
        "zalo" | "zalo_oa" => "zalo_oa",
        "facebook" | "messenger" | "facebook_messenger" => "facebook_messenger",
        "telegram" => "telegram",
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "Unsupported channel simulator" })),
            )
                .into_response();
        }
    };
    let text = body
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("Áo polo giá bao nhiêu?")
        .trim();
    let base = public_base_url(&headers);
    let reply = run_workspace_chat_ctx(&rt, text, norm, &base, None, "simulator-user").await;
    Json(json!({
        "ok": true,
        "simulated": true,
        "channel": norm,
        "reply": reply.reply,
        "matched_products": reply.matched_products,
        "attachments": reply.attachments,
        "hitl_created": reply.hitl_created,
        "pii_redacted": reply.pii_redacted,
        "latency_ms": reply.latency_ms
    }))
    .into_response()
}

fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some(val) = trimmed.strip_prefix(&format!("{name}=")) {
            if !val.trim().is_empty() {
                return Some(val.trim().to_string());
            }
        }
    }
    None
}

fn is_request_authenticated(rt: &AgentMeshRuntime, headers: &HeaderMap) -> bool {
    if !rt.workspace.auth_required() {
        return true;
    }
    if let Some(tok) = extract_cookie(headers, "am_session") {
        if rt.workspace.verify_session_token(&tok) {
            return true;
        }
    }
    if let Some(auth) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(tok) = auth.strip_prefix("Bearer ") {
            if rt.workspace.verify_session_token(tok) || rt.api_keys.verify(tok).is_ok() {
                return true;
            }
        }
    }
    false
}

async fn admin_auth_middleware(
    State(rt): State<Arc<AgentMeshRuntime>>,
    req: Request,
    next: Next,
) -> Response {
    if !rt.workspace.auth_required() {
        return next.run(req).await;
    }
    let path = req.uri().path();
    let method = req.method();
    let is_protected = (path.starts_with("/api/v1/workspace/")
        && !matches!(
            (method, path),
            (&Method::GET, "/api/v1/workspace/profile")
                | (&Method::GET, "/api/v1/workspace/catalog")
                | (&Method::GET, "/api/v1/workspace/qr.svg")
                | (&Method::POST, "/api/v1/workspace/orders")
                | (&Method::POST, "/api/v1/workspace/media/upload")
        ))
        || path.starts_with("/api/v1/integrations/")
        || path.starts_with("/api/v1/dev/")
        || path.starts_with("/api/v1/custom-tools")
        || path.starts_with("/api/v1/llm/")
        || path.starts_with("/api/v1/hitl")
        || path.starts_with("/api/v1/audit/")
        || (path == "/api/v1/auth/password");

    if !is_protected || is_request_authenticated(&rt, req.headers()) {
        return next.run(req).await;
    }
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "Authentication required", "auth_required": true })),
    )
        .into_response()
}

async fn auth_status_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    headers: HeaderMap,
) -> Json<Value> {
    let mut status = rt.workspace.auth_status();
    let authed = is_request_authenticated(&rt, &headers);
    if let Some(obj) = status.as_object_mut() {
        obj.insert("authenticated".into(), json!(authed));
    }
    Json(status)
}

async fn auth_login_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    let pw = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
    if !rt.workspace.verify_admin_password(pw) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Mật khẩu quản trị không đúng" })),
        )
            .into_response();
    }
    let tok = rt.workspace.issue_session_token();
    let cookie = format!("am_session={tok}; Path=/; HttpOnly; SameSite=Lax; Max-Age=43200");
    (
        [(header::SET_COOKIE, cookie)],
        Json(json!({ "ok": true, "token": tok })),
    )
        .into_response()
}

async fn auth_logout_handler() -> Response {
    let cookie = "am_session=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0".to_string();
    ([(header::SET_COOKIE, cookie)], Json(json!({ "ok": true }))).into_response()
}

async fn auth_password_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    let action = body.get("action").and_then(|v| v.as_str()).unwrap_or("set");
    if action == "clear" {
        return match rt.workspace.clear_admin_password() {
            Ok(()) => {
                Json(json!({ "ok": true, "auth": rt.workspace.auth_status() })).into_response()
            }
            Err(e) => (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response(),
        };
    }
    let pw = body.get("password").and_then(|v| v.as_str()).unwrap_or("");
    match rt.workspace.set_admin_password(pw) {
        Ok(()) => {
            let tok = rt.workspace.issue_session_token();
            let cookie = format!("am_session={tok}; Path=/; HttpOnly; SameSite=Lax; Max-Age=43200");
            (
                [(header::SET_COOKIE, cookie)],
                Json(json!({ "ok": true, "auth": rt.workspace.auth_status() })),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn list_apikeys_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    let keys = rt.api_keys.list_redacted();
    Json(json!({ "keys": keys, "count": keys.len() }))
}

async fn create_apikey_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Json(body): Json<Value>,
) -> Response {
    let id = body
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| agentmesh_core::kernel::trace::new_id("key"));
    let role = match body
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("research_analyst")
    {
        "cto_admin" | "admin" => ChatbotProfile::CtoAdmin,
        "ops_copilot" | "operator" => ChatbotProfile::OpsCopilot,
        _ => ChatbotProfile::ReadonlyAnalyst,
    }
    .to_role();
    let (token, rec) = rt.api_keys.issue(&id, &rt.default_tenant.tenant_id, role);
    rt.audit.record(
        &rt.default_tenant.tenant_id,
        "admin",
        "security",
        "apikey.issue",
        &rec.id,
        "ok",
        0,
        1,
    );
    Json(json!({ "token": token, "record": rec })).into_response()
}

async fn delete_apikey_handler(
    State(rt): State<Arc<AgentMeshRuntime>>,
    Path(id): Path<String>,
) -> Response {
    match rt.api_keys.delete(&id) {
        Ok(()) => {
            rt.audit.record(
                &rt.default_tenant.tenant_id,
                "admin",
                "security",
                "apikey.delete",
                &id,
                "ok",
                0,
                1,
            );
            Json(json!({ "deleted": id, "keys": rt.api_keys.list_redacted() })).into_response()
        }
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn ratelimit_stats_handler(State(rt): State<Arc<AgentMeshRuntime>>) -> Json<Value> {
    Json(rt.rate_limiter.stats())
}

pub fn openapi_spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "AgentMesh-RS API",
            "version": agentmesh_core::VERSION,
            "description": "Split Architecture: Shop Omnichannel Assistant (/app) + Pure-Rust MCP Security Gateway (/dev)"
        },
        "paths": {
            "/health": { "get": { "summary": "Liveness, readiness & MCP tool count" } },
            "/metrics": { "get": { "summary": "Prometheus OpenMetrics telemetry" } },
            "/mcp": { "post": { "summary": "MCP 2025-03-26 Streamable HTTP (built-in + shop + custom REST tools)" } },
            "/api/v1/chat": { "post": { "summary": "Grounded Vietnamese/English customer chat with PII masking & images" } },
            "/api/v1/workspace/profile": { "get": { "summary": "Get shop profile" }, "post": { "summary": "Atomic partial update of shop profile" } },
            "/api/v1/workspace/catalog": { "get": { "summary": "List shop catalog" } },
            "/api/v1/workspace/catalog/item": { "post": { "summary": "Add product item" } },
            "/api/v1/workspace/catalog/{sku}": { "put": { "summary": "Edit product item" }, "delete": { "summary": "Delete product item" } },
            "/api/v1/workspace/kb": { "get": { "summary": "List shop policies & FAQs" }, "post": { "summary": "Add policy/FAQ doc" } },
            "/api/v1/workspace/orders": { "get": { "summary": "List orders" }, "post": { "summary": "Create customer order (qty 1..=999)" } },
            "/api/v1/workspace/orders/{id}": { "delete": { "summary": "Delete order" } },
            "/api/v1/workspace/orders.csv": { "get": { "summary": "Export orders CSV" } },
            "/api/v1/workspace/media/upload": { "post": { "summary": "Upload safe PNG/JPG/WEBP/GIF/SVG image" } },
            "/api/v1/workspace/simulate/{channel}": { "post": { "summary": "Internal simulator (zalo/facebook/telegram) without HMAC 403" } },
            "/api/v1/webhooks/zalo": { "get": { "summary": "Verify Zalo webhook" }, "post": { "summary": "Zalo OA webhook events" } },
            "/api/v1/webhooks/facebook": { "get": { "summary": "Verify Meta Messenger webhook" }, "post": { "summary": "Messenger events" } },
            "/api/v1/webhooks/telegram": { "get": { "summary": "Verify Telegram webhook" }, "post": { "summary": "Telegram Bot events" } },
            "/api/v1/hitl": { "get": { "summary": "List approval queue items" } },
            "/api/v1/hitl/{id}/decide": { "post": { "summary": "Approve/reject HITL item with action dispatch" } },
            "/api/v1/custom-tools": { "get": { "summary": "List custom REST-to-MCP tools" }, "post": { "summary": "Register SSRF-guarded custom tool" } },
            "/api/v1/audit/recent": { "get": { "summary": "WAL-persisted SHA-256 audit log" } },
            "/api/v1/dev/apikeys": { "get": { "summary": "List scoped API keys" }, "post": { "summary": "Issue SHA-256 hashed API key" } },
            "/api/v1/dev/ratelimit": { "get": { "summary": "Live token-bucket rate limiter telemetry" } },
            "/api/v1/auth/status": { "get": { "summary": "Admin auth status" } },
            "/api/v1/auth/login": { "post": { "summary": "Sign in to admin session" } },
            "/api/v1/auth/password": { "post": { "summary": "Set or clear optional admin password" } }
        }
    })
}

#[cfg(test)]
mod approval_tests {
    use super::should_trigger_hitl;

    #[test]
    fn escalate_requests_above_the_discount_limit_and_refunds() {
        for question in [
            "Đổi trả ra sao, giảm giá 20% được không?",
            "Giảm 10,5 % cho em được không?",
            "Chiết khấu 11%",
            "Can I have a 15% discount?",
            "Tôi muốn hoàn tiền",
        ] {
            assert!(should_trigger_hitl(question), "{question}");
        }
    }

    #[test]
    fn leave_policy_questions_and_small_discounts_in_chat() {
        for question in [
            "Chính sách giảm giá 20% thế nào?",
            "Quy định hoàn tiền ra sao?",
            "Cho xin giảm giá 10%",
            "Giảm 5.5% được không?",
            "Tồn kho còn 20%?",
            "Áo giảm size 40 5%",
        ] {
            assert!(!should_trigger_hitl(question), "{question}");
        }
    }
}
