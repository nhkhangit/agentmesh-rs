# AgentMesh-RS Step-by-Step User & Deployment Guide

> **Product Landing Page & Intro Video:** https://geometal.store/agentmesh/  
> **Live Interactive Control Plane App:** https://geometal.store/agentmesh/app  
> **Online Documentation Portal:** https://geometal.store/agentmesh/docs  
> **GitHub Source (MIT):** https://github.com/nhkhangit/agentmesh-rs

---

## 1. What AgentMesh-RS Does (Plain Overview)

**AgentMesh-RS** is a 100% Pure-Rust integration fabric that connects AI models directly to real enterprise systems (ERP orders, CRM accounts, internal Hybrid RAG knowledge, SQL sandboxes) with deterministic guardrails:

- **Multi-Agent Collaboration (`A2A v1.0`):** Routes user requests across specialist agents (*CustomerCare, DeepResearch, SalesAdvisor, OpsCompliance*) and synthesizes grounded responses.
- **External Chatbot Hub (`MCP 2025-03-26`):** Exposes 26 enterprise tools to **Claude Desktop, Cursor, Windsurf, and Antigravity** with strict role profiles (`cto-admin`, `ops-copilot`, `readonly-analyst`).
- **Durable Workflows & Human Approvals (`HITL`):** Pauses sensitive mutations (such as SLA credits) with a structured JSON diff preview until an operator clicks **Approve** or **Reject**.
- **Full-Duplex Voice AI (`WS /ws/voice/{session}`):** Supports VAD, low-latency A2A lookup, chunked TTS frames, and sub-frame *Barge-In* interruption.
- **Security & Tamper-Evident Audit:** Automatically redacts PII (emails/phones) and hashes every operation into a verifiable SHA-256 chain.

---

## 2. Step 1 — Try It Live in Your Browser (Zero Install)

1. Open **https://geometal.store/agentmesh/** to watch the 50-second product intro video and overview.
2. Click **Open Live Demo App →** (**https://geometal.store/agentmesh/app**).
3. Pick one of the **3 Guided Business Scenarios** (*Delayed Order `ORD-1001`*, *VIP Churn Risk `Meridian Logistics`*, or *Voice AI Hotline*) to execute against the live Rust server and inspect the step-by-step response inline.
4. Explore the tabs: test **RBAC denied/allowed calls** in `Chatbot Hub (MCP)`, toggle live feature flags in `Security & SDK`, or stream WebSocket calls in `Voice AI Studio`.

---

## 3. Step 2 — Install & Run Locally in One Command

No Rust toolchain required for Windows or Linux x86_64:

- **Windows (PowerShell):**
  ```powershell
  irm https://geometal.store/agentmesh/install.ps1 | iex
  agentmesh serve --port 8090 --demo --open
  ```
- **Linux x86_64 / WSL2:**
  ```sh
  curl -fsSL https://geometal.store/agentmesh/install.sh | sh
  agentmesh serve --port 8090 --demo --open
  ```
- **macOS / ARM64 (Build from Source):**
  ```sh
  git clone https://github.com/nhkhangit/agentmesh-rs && cd agentmesh-rs
  cargo run --release --bin agentmesh -- serve --port 8090 --demo --open
  ```

Verify your local install:
```sh
agentmesh --version
agentmesh doctor
agentmesh benchmark --iters 500
```

---

## 4. Step 3 — Connect Claude Desktop, Cursor, Windsurf, or Antigravity

- **Local Stdio MCP (`claude_desktop_config.json`):**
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
- **Remote Streamable HTTP MCP:** Point `"url"` to `"https://geometal.store/agentmesh/mcp"` with `"transport": "streamable-http"` and `"headers": { "X-MCP-Profile": "ops-copilot" }`.

---

## 5. Step 4 — Integrate via Rust SDK or HTTP/JSON-RPC

```rust
use agentmesh_sdk::{AgentMeshClient, EmbeddedAgentMesh};

let mesh = EmbeddedAgentMesh::boot(true)?;
let res = mesh.ask_agents("Check ORD-1001 SLA")?;

let client = AgentMeshClient::connect("https://geometal.store/agentmesh");
let tools = client.list_mcp_tools().await?;
```

---

## 6. Step 5 — Self-Host on Your Own VPS (Systemd + Nginx + HTTPS)

1. Install the latest binary to `/opt/agentmesh-rs/agentmesh`.
2. Enable [deploy/systemd/agentmesh-rs.service](../deploy/systemd/agentmesh-rs.service) (`128M` memory limit; ~1.5 MB typical RSS).
3. Add [deploy/nginx/agentmesh-subpath.conf](../deploy/nginx/agentmesh-subpath.conf) to your Nginx HTTPS server block and run `sudo nginx -t && sudo systemctl reload nginx`.
