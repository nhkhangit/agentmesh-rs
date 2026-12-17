# Architecture — AgentMesh-RS (`100% Pure Rust`)

AgentMesh-RS organizes 50 enterprise capabilities across three cleanly decoupled Workspace Crates:

1. **`agentmesh-core` (`crates/agentmesh-core`)**
   - `kernel/`: Multi-Tenant Context, JSONL WAL + Atomic Snapshots, Layered Config, AES-256-GCM Secret Vault, Broadcast Event Bus, W3C TraceContext, 50-Feature Registry, Health & Graceful Drain.
   - `governance/`: RBAC + ABAC Policy Engine, Bidirectional PII/Secret Redactor (with Luhn PAN check), Prompt Injection Firewall, Adaptive Rate Limiter, 3-State Circuit Breaker, Retry + DLQ, FinOps Budget Guard, SHA-256 Hash-Chained Audit Ledger, HMAC Webhook Auth, Scoped API Keys, GDPR/SOC2 Residency Gate.
   - `adapters/`: Pluggable `EnterpriseAdapter` async trait + CRM Customer 360, ERP Order Fulfillment, Hybrid Knowledge RAG (BM25 + Dense Trigram Cosine RRF + ACLs), Markdown Chunker, SSRF-Guarded OpenAPI Connector, Read-Only SQL Analytics Sandbox, Signed Notifier, Helpdesk Ticketing, Business ROI Attribution, Tenant Response Cache, Dry-Run JSON Diff, P50/P95/P99 Latency Histograms.
   - `a2a/`: Spec-aligned A2A v1.0 AgentCard/Task/Message/Artifact schemas, Idempotent WAL TaskStore, 5 Specialist Agents (`Supervisor`, `CustomerCare`, `DeepResearch`, `SalesAdvisor`, `OpsCompliance`), Cycle-Safe Delegation Router, Temporal-style Durable DAG Engine, Linear-style HITL Triage Queue, Live Operator Steering, Prompt Template Registry, Automated Agent Evals, Autonomous Playbooks, Multi-Provider LLM Router, Nested Trace Waterfall, SSE Streaming.
   - `mcp/`: Full MCP `2025-03-26` Server exposing 26 Live Tools (12 Enterprise Data + 14 Orchestration & Intervention Control), 6 Resources, 6 Prompts, Dual Transports (`POST /mcp` Streamable HTTP + `agentmesh mcp-stdio`), Per-Chatbot RBAC Profiles, Inspector Log, Resource Subscriptions, JSON-RPC Batching, Client Config Generator.
   - `voice/`: Full-Duplex Voice AI FSM (`Idle`/`Listening`/`Thinking`/`Speaking`/`Interrupted`), RMS VAD, Sub-Frame Barge-In Canceller, Pluggable STT/TTS, WebSocket Protocol Frames, Call Transcript Archive + Warm Transfer.
2. **`agentmesh-sdk` (`crates/agentmesh-sdk`)**
   - `AgentMeshClient`: Typed async Rust HTTP/JSON-RPC client (`health`, `agent_card`, `dispatch_a2a`, `start_workflow`, `steer_workflow`, `decide_hitl`, `voice_turn`, `invoke_adapter`, `call_mcp_tool`).
   - `EmbeddedAgentMesh`: Zero-hop in-process Rust library mode to embed AgentMesh directly inside any Rust service and register custom `EnterpriseAdapter` implementations.
3. **`agentmesh-app` (`crates/agentmesh-app`)**
   - Single binary `agentmesh` packaging the Axum HTTP/SSE/OpenAPI 3.1 server, WebSocket endpoints (`/ws/voice/{session}`, `/ws/events`), Prometheus `/metrics`, CLI (`serve`, `mcp-stdio`, `doctor`, `call`, `benchmark`, `export-openapi`), and the zero-CDN Embedded Obsidian Control Plane UI (`index.html`, `styles.css`, `app.js`).
