//! Programmatic Stdio Transport Harness for Testing MCP Chatbot Interventions.

use std::io::Cursor;

use serde_json::Value;

use crate::kernel::tenant::TenantContext;
use crate::mcp::policy::ChatbotProfile;
use crate::mcp::transport::McpServer;

pub fn run_stdio_session(
    server: &McpServer,
    tenant: &TenantContext,
    profile: ChatbotProfile,
    requests: &[Value],
) -> Vec<Value> {
    let mut input = String::new();
    for req in requests {
        input.push_str(&req.to_string());
        input.push('\n');
    }
    let reader = Cursor::new(input.into_bytes());
    let mut output: Vec<u8> = Vec::new();
    let _ = server.serve_stdio(tenant, profile, reader, &mut output);
    let out_str = String::from_utf8_lossy(&output);
    out_str
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .collect()
}
