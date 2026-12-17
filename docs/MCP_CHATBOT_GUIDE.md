# MCP Chatbot Intervention Guide (`2025-03-26`)

External AI chatbots (Claude Desktop, Cursor, Antigravity, Windsurf, or custom MCP clients) can inspect enterprise state, trigger multi-agent research, pause/steer Durable Workflows, and approve HITL actions via **26 MCP Tools**, **6 Resources**, and **6 Prompts**.

## Option A — Stdio Transport (Claude Desktop / Local IDE)
```json
{
  "mcpServers": {
    "agentmesh-rs": {
      "command": "agentmesh",
      "args": ["mcp-stdio", "--profile", "cto-admin"],
      "env": { "AGENTMESH_TENANT": "acme-enterprise" }
    }
  }
}
```

## Option B — Streamable HTTP Transport (`POST /mcp`)
```json
{
  "mcpServers": {
    "agentmesh-rs-http": {
      "url": "http://127.0.0.1:8090/mcp",
      "transport": "streamable-http",
      "headers": { "X-MCP-Profile": "ops-copilot" }
    }
  }
}
```

## RBAC Chatbot Profiles
- `readonly-analyst`: Read CRM/ERP/RAG/SQL/Audit (`crm_upsert_account` & mutations denied).
- `ops-copilot`: Support & workflow intervention (`workflow_start`, `workflow_steer_resume`, `helpdesk_*`).
- `cto-admin`: Full platform control (`*`).
