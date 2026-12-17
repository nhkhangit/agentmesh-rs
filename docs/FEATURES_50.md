# Complete 50 Enterprise Features Catalog (`agentmesh-rs`)

Every capability below is implemented in Pure Rust, registered live inside `CapabilityRegistry`, and verified via automated tests.

| # | Category | Feature Name | Module (`agentmesh_core::`) |
| :-: | :--- | :--- | :--- |
| 1 | Kernel | Multi-Tenant Context & Tier Quotas | `kernel::tenant` |
| 2 | Kernel | Append-Only JSONL WAL & Atomic Snapshots | `kernel::wal` |
| 3 | Kernel | Layered Runtime Config Loader (`ENV`/File) | `kernel::config` |
| 4 | Kernel | AES-256-GCM Secret Vault at Rest | `kernel::vault` |
| 5 | Kernel | Distributed Event Bus & Replay Buffer | `kernel::event_bus` |
| 6 | Kernel | W3C `traceparent` & Monotonic IDs | `kernel::trace` |
| 7 | Kernel | Dynamic 50-Feature Capability Registry | `kernel::registry` |
| 8 | Kernel | Health Probes (`Live`/`Ready`) & Drain | `kernel::health` |
| 9 | Governance | RBAC + ABAC Wildcard Scope Engine | `governance::rbac` |
| 10 | Governance | Bidirectional PII, Luhn PAN & Secret Redactor | `governance::pii` |
| 11 | Governance | Prompt Injection & Jailbreak Firewall | `governance::firewall` |
| 12 | Governance | Per-Tenant Adaptive Rate Limiter | `governance::ratelimit` |
| 13 | Governance | Three-State Circuit Breaker (`Closed`/`Open`/`HalfOpen`) | `governance::resilience` |
| 14 | Governance | Exponential Backoff Retry & Replayable DLQ | `governance::dlq` |
| 15 | Governance | FinOps Token Metering & Hard Budget Guard | `governance::finops` |
| 16 | Governance | Tamper-Evident SHA-256 Hash-Chained Audit Ledger | `governance::audit` |
| 17 | Governance | HMAC-SHA256 Webhook Auth & Replay Guard | `governance::webhook` |
| 18 | Governance | Scoped API Key Lifecycle Manager | `governance::apikeys` |
| 19 | Governance | GDPR/SOC2 Residency & Export Compliance Gate | `governance::compliance` |
| 20 | Adapters | Pluggable `EnterpriseAdapter` Async SDK & Registry | `adapters::sdk` |
| 21 | Adapters | CRM Customer 360 Enterprise Adapter | `adapters::crm` |
| 22 | Adapters | ERP Order Fulfillment, Inventory & SLA Adapter | `adapters::erp` |
| 23 | Adapters | ACL-Isolated Hybrid Knowledge RAG (BM25 + RRF) | `adapters::rag` |
| 24 | Adapters | Markdown Section Chunker & Citation Indexer | `adapters::chunker` |
| 25 | Adapters | SSRF-Guarded OpenAPI/REST HTTP Connector | `adapters::openapi` |
| 26 | Adapters | Read-Only Analytical SQL Sandbox (`SELECT`/`WITH`) | `adapters::sql_sandbox` |
| 27 | Adapters | Signed Outbound Webhook Notifier (Slack/Teams) | `adapters::notifier` |
| 28 | Adapters | Helpdesk Ticketing & P0 SLA Escalation | `adapters::helpdesk` |
| 29 | Adapters | Business ROI & Revenue Attribution Engine | `adapters::roi` |
| 30 | Adapters | Tenant-Scoped TTL Response Cache | `adapters::cache` |
| 31 | Adapters | Adapter Dry-Run Mutation & JSON Diff Preview | `adapters::diff` |
| 32 | Adapters | Per-Adapter `P50`/`P95`/`P99` Latency Histograms | `adapters::metrics` |
| 33 | A2A & Workflows | A2A v1.0 Protocol Models (`AgentCard`, `Task`) | `a2a::models` |
| 34 | A2A & Workflows | Idempotent `messageId` A2A TaskStore | `a2a::store` |
| 35 | A2A & Workflows | 5 Collaborating Specialist Enterprise Agents | `a2a::agents` |
| 36 | A2A & Workflows | Cycle-Guarded Multi-Agent Delegation Router | `a2a::router` |
| 37 | A2A & Workflows | Temporal-Style Durable DAG Workflow Checkpoints | `a2a::workflow` |
| 38 | A2A & Workflows | Linear-Style HITL Triage & Approval Queue | `a2a::hitl` |
| 39 | A2A & Workflows | Live Operator Steering & Mid-Flight Takeover | `a2a::steering` |
| 40 | A2A & Workflows | Semver Prompt Template Registry & Interpolation | `a2a::prompts` |
| 41 | A2A & Workflows | Automated Agent Groundedness & Safety Evals | `a2a::evals` |
| 42 | A2A & Workflows | Autonomous Event-Triggered Playbook Rules | `a2a::playbooks` |
| 43 | A2A & Workflows | Multi-Provider LLM Router & Fallback Chain | `a2a::llm_router` |
| 44 | A2A & Workflows | Langfuse-Style Nested Trace Waterfall Collector | `a2a::tracer` |
| 45 | A2A & Workflows | A2A `message/stream` SSE Event Streaming | `a2a::sse` |
| 46 | MCP & Voice | MCP `2025-03-26` JSON-RPC 2.0 Protocol Core | `mcp::protocol` |
| 47 | MCP & Voice | 12 Enterprise Data MCP Tools | `mcp::tools_data` |
| 48 | MCP & Voice | 14 Orchestration Control & Intervention MCP Tools | `mcp::tools_ctrl` |
| 49 | MCP & Voice | 6 Live MCP Resources & 6 Enterprise Prompts | `mcp::resources` |
| 50 | MCP & Voice | Dual MCP Transports (`POST /mcp` + `mcp-stdio`) + Voice AI | `mcp::transport` & `voice::*` |
