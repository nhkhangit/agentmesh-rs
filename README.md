<div align="center">
  <h1>AgentMesh-RS</h1>
  <p><strong>100% Pure-Rust Single-Binary Enterprise AI Integration Fabric</strong></p>
  <p>
    <strong>50 Enterprise Features</strong> · <strong>A2A v1.0</strong> · <strong>MCP 2025-03-26</strong> ·
    <strong>Full-Duplex Voice AI</strong> · <strong>Rust SDK</strong> · <strong>Embedded Control Plane UI</strong>
  </p>
  <p>
    <a href="https://github.com/nhkhangit/agentmesh-rs/actions/workflows/ci.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/nhkhangit/agentmesh-rs/ci.yml?branch=main&label=CI&style=flat-square" alt="CI" />
    </a>
    <a href="https://github.com/nhkhangit/agentmesh-rs/releases/latest">
      <img src="https://img.shields.io/badge/release-v0.112.0-38bdf8?style=flat-square" alt="Release v0.112.0" />
    </a>
    <a href="./LICENSE">
      <img src="https://img.shields.io/badge/license-MIT-22c55e?style=flat-square" alt="MIT License" />
    </a>
    <img src="https://img.shields.io/badge/rust-100%25%20Pure%20Rust-f59e0b?style=flat-square" alt="Pure Rust" />
    <img src="https://img.shields.io/badge/GitFlow-111%2B%20releases-0ea5e9?style=flat-square" alt="GitFlow Releases" />
  </p>
</div>

---

**AgentMesh-RS** connects your enterprise systems (**CRM, ERP, Hybrid RAG Knowledge Bases, Read-Only SQL, Helpdesk, OpenAPI/REST, Outbound Webhooks**) AND omnichannel storefronts (**Zalo OA/Personal, Facebook Messenger Fanpage, Telegram Bot, WordPress 1-Click .zip, Web Widget**) into governed **Multi-Agent (`A2A v1.0`)**, **Chatbot Control (`MCP 2025-03-26`)**, and **Real-Time Voice (`VAD + Barge-In`)** channels — packaged as a **`~9.5 MiB` single binary**, a **Rust SDK (`agentmesh-sdk`)**, and an **embedded Control Plane UI**.

### Live Product Portal, Subdomain, Video & Step-by-Step Guides

| Resource | Link | Description |
| :--- | :--- | :--- |
| **Dedicated Subdomain & Portal** | [**agentmesh.geometal.store**](https://agentmesh.geometal.store) *(also at [geometal.store/agentmesh/](https://geometal.store/agentmesh/))* | Flagship Product Landing Page, 1280×720 Vietnamese/captioned intro video & quick launch |
| **3-Click Shop Workspace & Studio** | [**agentmesh.geometal.store/app**](https://agentmesh.geometal.store/app) | Dual-Mode Control Plane (Shop Owner & Engineer/CTO), Zalo/Messenger/Telegram webhooks, MCP 26+ tools & HITL queue |
| **Boutique Customer Chat** | [**agentmesh.geometal.store/chat**](https://agentmesh.geometal.store/chat) | Embeddable customer concierge with live inventory pricing, PII masking & one-tap lead orders |
| **Step-by-Step Documentation Portal** | [**agentmesh.geometal.store/docs**](https://agentmesh.geometal.store/docs) | Interactive bilingual (VI / EN) walkthrough from 0 to dedicated subdomain hosting |
| **Markdown Guides (Repo)** | [`STEP_BY_STEP_GUIDE_VI.md`](./docs/STEP_BY_STEP_GUIDE_VI.md) · [`EN`](./docs/STEP_BY_STEP_GUIDE_EN.md) | Printable & GitHub-browsable step-by-step manuals |

---

## Visual Control Plane Gallery (Verified in Headless Chrome)

| Executive Overview (`1440×900` Obsidian Studio) | Temporal Workflow DAG & Linear HITL Diff Gate (`1440×900`) |
| :---: | :---: |
| ![Overview Desktop](./docs/assets/ui-desktop-dark.png) | ![Workflow DAG and HITL](./docs/assets/ui-desktop-views.png) |

<div align="center">
  <img src="./docs/assets/ui-mobile-responsive.png" alt="Mobile 390px Responsive Control Plane" width="320" />
  <br />
  <sub><em>Verified fluid mobile layout at <code>390×844</code> (<code>scrollWidth === 390</code>) with native <code>popover="auto"</code> drawer &amp; <code>&lt;dialog&gt;</code> modals.</em></sub>
</div>

---

## Measured Pure-Rust Performance

From `./target/release/agentmesh benchmark --iters 1000` (single release binary: `9,706,744` bytes):

| Workload | Iterations | Total Time | Avg Latency | Throughput |
| :--- | :---: | :---: | :---: | :---: |
| **A2A Multi-Agent Delegation** (`message/send` + firewall + idempotency + ROI + SHA-256 audit) | `1,000` | `93.82 ms` | `0.094 ms` | **`10,659 ops/sec`** |
| **MCP `2025-03-26` Tool Dispatch** (`tools/call` -> `erp_lookup_order` + RBAC + Inspector) | `1,000` | `23.56 ms` | `0.024 ms` | **`42,449 ops/sec`** |

See [`docs/BENCHMARKS.md`](./docs/BENCHMARKS.md) and [`docs/VERIFICATION.md`](./docs/VERIFICATION.md).

---

## Quickstart (3 Ways to Connect)

### 1. Packaged Single Binary & Live Web Control Plane
```bash
cargo run --release -p agentmesh-app -- serve --port 8090 --demo
# Open http://127.0.0.1:8090 (Ctrl+K Command Palette, keys 1-8, Obsidian/Daylight toggle)
```

### 2. Connect External Chatbots via MCP (`2025-03-26`)
Expose **26 Enterprise Data & Control Tools**, **6 Live Resources**, and **6 Prompts** over Stdio (`agentmesh mcp-stdio --profile cto-admin`) or Streamable HTTP (`POST /mcp`).
See [`docs/MCP_CHATBOT_GUIDE.md`](./docs/MCP_CHATBOT_GUIDE.md).

### 3. Connect via Rust Code (`agentmesh-sdk`)
```rust
use agentmesh_sdk::{AgentMeshClient, EmbeddedAgentMesh};
use serde_json::json;

// Option A: Zero-hop in-process embedding inside your Rust backend
let mesh = EmbeddedAgentMesh::boot(true)?;
let task = mesh.ask_agents("Check order ORD-1001 SLA and Nova Retail upgrade")?;
let roi = mesh.call_mcp_tool("roi_get_summary", json!({}));

// Option B: Remote HTTP/SSE/WS client
let client = AgentMeshClient::connect("http://127.0.0.1:8090");
let wf = client.start_workflow("sla-credit-mitigation", Some(2)).await?;
```
See runnable samples in [`examples/`](./examples/) and [`docs/SDK_GUIDE.md`](./docs/SDK_GUIDE.md).

### 4. Docker Compose + Prometheus
```bash
docker compose up --build
```

---

## Architecture & 50 Enterprise Capabilities

| Layer | Highlights | Reference |
| :--- | :--- | :--- |
| **Core Kernel (Features #1–#8)** | Multi-Tenant Quotas, JSONL WAL + Atomic Snapshots, AES-256-GCM Secret Vault, Event Bus, W3C `traceparent`, 50-Feature Registry, Drain Health | [`docs/FEATURES_50.md`](./docs/FEATURES_50.md) |
| **Governance & FinOps (#9–#19)** | RBAC+ABAC, Bidirectional PII/Luhn PAN Redactor, Prompt Firewall, Rate Limiter, 3-State Circuit Breaker, DLQ, FinOps Budget Guard, SHA-256 Audit Chain | [`docs/ARCHITECTURE.md`](./docs/ARCHITECTURE.md) |
| **Pluggable Adapters (#20–#32)** | CRM 360, ERP Orders/SLA, Hybrid RAG (`BM25 + Cosine RRF + ACL`), Markdown Chunker, SSRF OpenAPI, SQL Sandbox, Signed Notifier, Helpdesk, ROI, Cache, Diff | [`crates/agentmesh-core/src/adapters`](./crates/agentmesh-core/src/adapters) |
| **A2A & Durable DAGs (#33–#45)** | A2A v1.0 (`AgentCard`, `SSE`), 5 Specialist Agents, Temporal-style Checkpoints, Linear-style HITL Queue, Live Operator Steering, Evals, Nested Trace Waterfall | [`crates/agentmesh-core/src/a2a`](./crates/agentmesh-core/src/a2a) |
| **MCP & Voice AI (#46–#50)** | 26 core MCP tools (`12 Data + 14 Control`) and 3 shop tools when a workspace is attached, 6 Resources, 6 Prompts, Stdio + HTTP, RBAC Chatbot Profiles, Full-Duplex Voice FSM (`RMS VAD + Barge-In`) | [`docs/MCP_CHATBOT_GUIDE.md`](./docs/MCP_CHATBOT_GUIDE.md) |

---

## Strict GitFlow & 100 Minor Releases (`v0.1.0` -> `v0.100.0`)

Every capability, UI module, benchmark, and verification suite was shipped through strict **GitFlow** (`feature/*` → `develop` → `release/v0.N.0` → `main` + annotated tag → back-merge `develop`) culminating in **`v0.100.0`**.
Inspect [`CHANGELOG.md`](./CHANGELOG.md) and [`docs/GITFLOW.md`](./docs/GITFLOW.md).
