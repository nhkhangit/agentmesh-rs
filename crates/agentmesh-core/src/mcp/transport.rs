//! Feature #50: Dual MCP Transports (Streamable HTTP JSON-RPC + Stdio Chatbot Loop).

use std::io::{BufRead, Write};
use std::sync::Arc;
use std::time::Instant;

use serde_json::{json, Value};

use crate::kernel::tenant::TenantContext;
use crate::mcp::{
    batch::handle_maybe_batch,
    inspector::McpInspector,
    policy::ChatbotProfile,
    protocol::{initialize_result, jsonrpc_err, jsonrpc_ok, tool_text_result, McpToolDef},
    resources::{get_prompt, list_prompts, list_resources, read_resource},
    subscriptions::SubscriptionRegistry,
    tools_ctrl::{control_tool_definitions, execute_control_tool, ControlToolsContext},
    tools_data::{data_tool_definitions, execute_data_tool, DataToolsContext},
};
use crate::workspace::WorkspaceStore;

#[derive(Debug, Clone)]
pub struct McpServer {
    pub data_ctx: DataToolsContext,
    pub ctrl_ctx: ControlToolsContext,
    pub inspector: Arc<McpInspector>,
    pub subscriptions: Arc<SubscriptionRegistry>,
    pub workspace: Option<Arc<WorkspaceStore>>,
}

impl McpServer {
    pub fn list_tools(&self) -> Vec<McpToolDef> {
        let mut all = data_tool_definitions();
        all.extend(control_tool_definitions());
        if let Some(ref ws) = self.workspace {
            all.extend(shop_tool_definitions());
            all.extend(ws.custom_mcp_definitions());
        }
        all
    }

    pub fn handle_payload(
        &self,
        tenant: &TenantContext,
        profile: ChatbotProfile,
        payload: Value,
    ) -> Option<Value> {
        handle_maybe_batch(payload, |req| self.handle_single(tenant, profile, req))
    }

    pub fn handle_single(
        &self,
        tenant: &TenantContext,
        profile: ChatbotProfile,
        req: Value,
    ) -> Option<Value> {
        let id_opt = req.get("id").cloned();
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        if method == "notifications/initialized" || id_opt.is_none() || id_opt == Some(Value::Null)
        {
            // MCP notifications omit a non-null response ID; reject invalid requests with non-null check
            if method == "notifications/initialized" {
                return None;
            }
            if id_opt == Some(Value::Null) || id_opt.is_none() {
                return Some(jsonrpc_err(
                    Value::Null,
                    -32600,
                    "JSON-RPC id must be non-null for MCP requests",
                ));
            }
        }
        let id = id_opt.unwrap_or(Value::Null);

        match method {
            "initialize" => Some(jsonrpc_ok(id, initialize_result())),
            "ping" => Some(jsonrpc_ok(id, json!({}))),
            "tools/list" => {
                let defs = self.list_tools();
                Some(jsonrpc_ok(id, json!({ "tools": defs })))
            }
            "tools/call" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let t0 = Instant::now();
                let defs = self.list_tools();
                let Some(def) = defs.into_iter().find(|t| t.name == name) else {
                    return Some(jsonrpc_ok(
                        id,
                        tool_text_result(
                            json!({ "error": format!("Unknown MCP tool '{name}'") }),
                            true,
                        ),
                    ));
                };

                if let Err(err) = profile.authorize_tool(tenant, &def.required_scope) {
                    self.inspector.record(
                        &format!("{profile:?}"),
                        "tools/call",
                        name,
                        args,
                        false,
                        t0.elapsed().as_millis() as u64,
                    );
                    return Some(jsonrpc_ok(
                        id,
                        tool_text_result(json!({ "error": err.to_string() }), true),
                    ));
                }

                let exec = execute_data_tool(&self.data_ctx, tenant, name, &args)
                    .or_else(|| execute_control_tool(&self.ctrl_ctx, tenant, name, &args))
                    .or_else(|| {
                        self.workspace.as_ref().and_then(|ws| {
                            execute_shop_tool(ws, &self.data_ctx, tenant, name, &args)
                        })
                    })
                    .or_else(|| {
                        self.workspace.as_ref().and_then(|ws| {
                            let tool = ws.get_custom_tool(name)?;
                            if tool.requires_approval {
                                let item = self.ctrl_ctx.hitl.submit(
                                    &tenant.tenant_id,
                                    &format!("Duyệt gọi Custom REST Tool `{}`", tool.name),
                                    &format!("{profile:?}"),
                                    &tool.name,
                                    "P1",
                                    json!({
                                        "tool": tool.name,
                                        "method": tool.method,
                                        "url_template": tool.url_template,
                                        "arguments": args
                                    }),
                                );
                                return Some(Ok(json!({
                                    "status": "pending_approval",
                                    "hitl_id": item.item_id,
                                    "message": format!("Tool '{}' paused in Approval Queue ({})", tool.name, item.item_id)
                                })));
                            }
                            let exec_res = match tokio::runtime::Handle::try_current() {
                                Ok(handle) => tokio::task::block_in_place(|| {
                                    handle.block_on(ws.execute_custom_tool(&tool, &args))
                                }),
                                Err(_) => match tokio::runtime::Builder::new_current_thread()
                                    .enable_all()
                                    .build()
                                {
                                    Ok(rt) => rt.block_on(ws.execute_custom_tool(&tool, &args)),
                                    Err(e) => {
                                        Err(crate::MeshError::Internal(format!(
                                            "tokio runtime error: {e}"
                                        )))
                                    }
                                },
                            };
                            Some(exec_res.map(|val| {
                                let raw = serde_json::to_string(&val).unwrap_or_default();
                                let pii =
                                    crate::governance::pii::redact_pii_and_secrets(&raw);
                                serde_json::from_str::<Value>(&pii.sanitized).unwrap_or(val)
                            }))
                        })
                    });

                let dur = t0.elapsed().as_millis().max(1) as u64;
                match exec {
                    Some(Ok(val)) => {
                        self.inspector.record(
                            &format!("{profile:?}"),
                            "tools/call",
                            name,
                            args,
                            true,
                            dur,
                        );
                        Some(jsonrpc_ok(id, tool_text_result(val, false)))
                    }
                    Some(Err(err)) => {
                        self.inspector.record(
                            &format!("{profile:?}"),
                            "tools/call",
                            name,
                            args,
                            false,
                            dur,
                        );
                        Some(jsonrpc_ok(
                            id,
                            tool_text_result(json!({ "error": err.to_string() }), true),
                        ))
                    }
                    None => Some(jsonrpc_ok(
                        id,
                        tool_text_result(
                            json!({ "error": format!("Unimplemented tool '{name}'") }),
                            true,
                        ),
                    )),
                }
            }
            "resources/list" => Some(jsonrpc_ok(id, json!({ "resources": list_resources() }))),
            "resources/read" => {
                let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
                match read_resource(uri, tenant, &self.ctrl_ctx, &self.data_ctx) {
                    Ok(res) => Some(jsonrpc_ok(id, res)),
                    Err(e) => Some(jsonrpc_err(id, -32002, &e.to_string())),
                }
            }
            "resources/subscribe" => {
                let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
                self.subscriptions.subscribe(uri);
                Some(jsonrpc_ok(id, json!({ "subscribed": uri })))
            }
            "resources/unsubscribe" => {
                let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
                self.subscriptions.unsubscribe(uri);
                Some(jsonrpc_ok(id, json!({ "unsubscribed": uri })))
            }
            "prompts/list" => Some(jsonrpc_ok(id, json!({ "prompts": list_prompts() }))),
            "prompts/get" => {
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match get_prompt(name, &args) {
                    Ok(res) => Some(jsonrpc_ok(id, res)),
                    Err(e) => Some(jsonrpc_err(id, -32002, &e.to_string())),
                }
            }
            other => Some(jsonrpc_err(
                id,
                -32601,
                &format!("method '{other}' not found"),
            )),
        }
    }

    pub fn serve_stdio<R: BufRead, W: Write>(
        &self,
        tenant: &TenantContext,
        profile: ChatbotProfile,
        reader: R,
        mut writer: W,
    ) -> std::io::Result<usize> {
        let mut processed = 0_usize;
        for line_res in reader.lines() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            processed += 1;
            let resp = match serde_json::from_str::<Value>(trimmed) {
                Ok(val) => self.handle_payload(tenant, profile, val),
                Err(e) => Some(jsonrpc_err(
                    Value::Null,
                    -32700,
                    &format!("Parse error: {e}"),
                )),
            };
            if let Some(out) = resp {
                let encoded = serde_json::to_string(&out).unwrap_or_default();
                writeln!(writer, "{encoded}")?;
                writer.flush()?;
            }
        }
        Ok(processed)
    }
}

fn shop_tool_definitions() -> Vec<McpToolDef> {
    vec![
        McpToolDef {
            name: "shop_list_catalog".into(),
            description: "List or search live shop products, prices (VND), stock, and image URLs."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Optional search query" },
                    "limit": { "type": "integer", "description": "Max items (default 20)" }
                }
            }),
            required_scope: "read:*".into(),
        },
        McpToolDef {
            name: "shop_search_kb".into(),
            description: "Search live shop policies, FAQs, size charts, and delivery rules.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Question or keyword" },
                    "limit": { "type": "integer", "description": "Max hits (default 5)" }
                },
                "required": ["query"]
            }),
            required_scope: "read:*".into(),
        },
        McpToolDef {
            name: "shop_list_orders".into(),
            description: "List recent customer orders placed via the shop chat widget.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string", "description": "Optional filter: moi, da_goi, hoan_tat, huy" }
                }
            }),
            required_scope: "read:*".into(),
        },
    ]
}

fn execute_shop_tool(
    ws: &WorkspaceStore,
    data_ctx: &DataToolsContext,
    tenant: &TenantContext,
    name: &str,
    args: &Value,
) -> Option<crate::MeshResult<Value>> {
    match name {
        "shop_list_catalog" => {
            let q = args
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(20)
                .clamp(1, 100) as usize;
            let items = if q.is_empty() {
                ws.list_catalog().into_iter().take(limit).collect()
            } else {
                ws.search_catalog(q, limit)
            };
            Some(Ok(json!({ "count": items.len(), "items": items })))
        }
        "shop_search_kb" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(5)
                .clamp(1, 20) as usize;
            let hits = data_ctx
                .rag
                .query(&tenant.tenant_id, "research_analyst", q, limit);
            Some(Ok(json!({ "count": hits.len(), "hits": hits })))
        }
        "shop_list_orders" => {
            let filter = args
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let orders: Vec<_> = ws
                .list_orders()
                .into_iter()
                .filter(|o| filter.is_empty() || o.status == filter)
                .collect();
            Some(Ok(json!({ "count": orders.len(), "orders": orders })))
        }
        _ => None,
    }
}
