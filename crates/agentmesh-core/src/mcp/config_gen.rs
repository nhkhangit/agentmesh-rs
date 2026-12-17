//! Ready-to-Paste MCP Client Configuration Generator (Claude Desktop, Cursor, Antigravity, Windsurf).

use serde_json::{json, Value};

pub fn generate_client_configs(base_url: &str, binary_path: &str) -> Value {
    let url = format!("{}/mcp", base_url.trim_end_matches('/'));
    json!({
        "stdio_claude_desktop": {
            "mcpServers": {
                "agentmesh-rs": {
                    "command": binary_path,
                    "args": ["mcp-stdio", "--profile", "cto-admin"],
                    "env": { "AGENTMESH_TENANT": "acme-enterprise" }
                }
            }
        },
        "http_cursor_windsurf_antigravity": {
            "mcpServers": {
                "agentmesh-rs-http": {
                    "url": url,
                    "transport": "streamable-http",
                    "headers": {
                        "X-MCP-Profile": "cto-admin"
                    }
                }
            }
        }
    })
}
