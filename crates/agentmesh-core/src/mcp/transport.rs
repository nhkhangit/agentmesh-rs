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
                    .or_else(|| execute_control_tool(&self.ctrl_ctx, tenant, name, &args));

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
