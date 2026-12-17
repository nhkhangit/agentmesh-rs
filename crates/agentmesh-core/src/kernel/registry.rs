//! Feature #7: Dynamic Capability & 50-Feature Catalog Registry.

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureDescriptor {
    pub id: u16,
    pub slug: String,
    pub name: String,
    pub category: String,
    pub module_path: String,
    pub enabled: bool,
    pub description: String,
}

#[derive(Debug)]
pub struct CapabilityRegistry {
    features: RwLock<Vec<FeatureDescriptor>>,
}

impl CapabilityRegistry {
    pub fn with_enterprise_catalog() -> Self {
        Self {
            features: RwLock::new(default_50_features()),
        }
    }

    pub fn list(&self) -> Vec<FeatureDescriptor> {
        self.features.read().clone()
    }

    pub fn enabled_count(&self) -> usize {
        self.features.read().iter().filter(|f| f.enabled).count()
    }

    pub fn set_enabled(&self, slug: &str, enabled: bool) -> MeshResult<FeatureDescriptor> {
        let mut guard = self.features.write();
        let item = guard
            .iter_mut()
            .find(|f| f.slug == slug)
            .ok_or_else(|| MeshError::NotFound(format!("unknown feature '{slug}'")))?;
        item.enabled = enabled;
        Ok(item.clone())
    }
}

fn feat(id: u16, slug: &str, name: &str, cat: &str, modp: &str, desc: &str) -> FeatureDescriptor {
    FeatureDescriptor {
        id,
        slug: slug.into(),
        name: name.into(),
        category: cat.into(),
        module_path: modp.into(),
        enabled: true,
        description: desc.into(),
    }
}

pub fn default_50_features() -> Vec<FeatureDescriptor> {
    vec![
        feat(
            1,
            "multi-tenant-context",
            "Multi-Tenant Context",
            "Kernel",
            "kernel::tenant",
            "Workspace scoping & tier quotas",
        ),
        feat(
            2,
            "durable-wal-persistence",
            "Durable WAL Persistence",
            "Kernel",
            "kernel::wal",
            "Append-only JSONL WAL & atomic snapshots",
        ),
        feat(
            3,
            "layered-config-loader",
            "Layered Config Loader",
            "Kernel",
            "kernel::config",
            "Defaults -> JSON -> ENV layered reload",
        ),
        feat(
            4,
            "aes-gcm-secret-vault",
            "AES-256-GCM Secret Vault",
            "Kernel",
            "kernel::vault",
            "Encrypted credential storage at rest",
        ),
        feat(
            5,
            "distributed-event-bus",
            "Distributed Event Bus",
            "Kernel",
            "kernel::event_bus",
            "Broadcast event stream & replay buffer",
        ),
        feat(
            6,
            "w3c-trace-correlation",
            "W3C TraceContext",
            "Kernel",
            "kernel::trace",
            "Traceparent correlation & monotonic IDs",
        ),
        feat(
            7,
            "capability-plugin-registry",
            "Capability Registry",
            "Kernel",
            "kernel::registry",
            "Dynamic 50-feature catalog & toggles",
        ),
        feat(
            8,
            "health-graceful-shutdown",
            "Health & Graceful Shutdown",
            "Kernel",
            "kernel::health",
            "Liveness, readiness & drain signal",
        ),
        feat(
            9,
            "rbac-abac-policy-engine",
            "RBAC + ABAC Policy Engine",
            "Governance",
            "governance::rbac",
            "Role & wildcard scope enforcement",
        ),
        feat(
            10,
            "bidirectional-pii-guardrail",
            "Bidirectional PII Guardrail",
            "Governance",
            "governance::pii",
            "Email, phone, Luhn PAN & key redaction",
        ),
        feat(
            11,
            "prompt-injection-firewall",
            "Prompt Injection Firewall",
            "Governance",
            "governance::firewall",
            "Heuristic risk scoring & sanitization",
        ),
        feat(
            12,
            "adaptive-rate-limiter",
            "Adaptive Rate Limiter",
            "Governance",
            "governance::ratelimit",
            "Per-tenant token bucket throttling",
        ),
        feat(
            13,
            "three-state-circuit-breaker",
            "Three-State Circuit Breaker",
            "Governance",
            "governance::resilience",
            "Closed/Open/HalfOpen fault isolation",
        ),
        feat(
            14,
            "retry-dlq-engine",
            "Retry & Dead-Letter Queue",
            "Governance",
            "governance::dlq",
            "Exponential backoff & replayable DLQ",
        ),
        feat(
            15,
            "finops-budget-guard",
            "FinOps Budget Guard",
            "Governance",
            "governance::finops",
            "Token pricing, cost tracking & hard caps",
        ),
        feat(
            16,
            "hash-chained-audit-ledger",
            "Hash-Chained Audit Ledger",
            "Governance",
            "governance::audit",
            "SHA-256 tamper-evident audit chain",
        ),
        feat(
            17,
            "hmac-webhook-security",
            "HMAC-SHA256 Webhook Auth",
            "Governance",
            "governance::webhook",
            "Replay-safe request signing & verify",
        ),
        feat(
            18,
            "scoped-api-key-auth",
            "Scoped API Key Manager",
            "Governance",
            "governance::apikeys",
            "Hashed tokens, rotation & revocation",
        ),
        feat(
            19,
            "compliance-residency-gate",
            "GDPR/SOC2 Residency Gate",
            "Governance",
            "governance::compliance",
            "Region pinning & export sanitization",
        ),
        feat(
            20,
            "adapter-trait-sdk",
            "Pluggable Adapter SDK",
            "Adapters",
            "adapters::sdk",
            "Uniform EnterpriseAdapter trait & registry",
        ),
        feat(
            21,
            "crm-customer-360-adapter",
            "CRM Customer 360 Adapter",
            "Adapters",
            "adapters::crm",
            "Accounts, contacts, tiers & upsert",
        ),
        feat(
            22,
            "erp-order-fulfillment-adapter",
            "ERP Order Fulfillment",
            "Adapters",
            "adapters::erp",
            "Orders, stock reserve, SLA & refunds",
        ),
        feat(
            23,
            "hybrid-rag-engine",
            "Hybrid Knowledge RAG",
            "Adapters",
            "adapters::rag",
            "BM25 + dense cosine RRF + ACL filter",
        ),
        feat(
            24,
            "document-chunker-indexer",
            "Document Chunker & Indexer",
            "Adapters",
            "adapters::chunker",
            "Markdown ingestion & source citations",
        ),
        feat(
            25,
            "openapi-http-connector",
            "OpenAPI REST Connector",
            "Adapters",
            "adapters::openapi",
            "SSRF-guarded reqwest + Circuit Breaker",
        ),
        feat(
            26,
            "sql-readonly-sandbox",
            "Read-Only SQL Sandbox",
            "Adapters",
            "adapters::sql_sandbox",
            "Safe analytical query guard & row caps",
        ),
        feat(
            27,
            "outbound-webhook-notifier",
            "Outbound Webhook Notifier",
            "Adapters",
            "adapters::notifier",
            "Signed Slack/Teams/Webhook dispatch",
        ),
        feat(
            28,
            "helpdesk-ticketing-adapter",
            "Helpdesk Ticketing Adapter",
            "Adapters",
            "adapters::helpdesk",
            "Create, escalate & SLA breach monitor",
        ),
        feat(
            29,
            "business-roi-attribution",
            "Business ROI Attribution",
            "Adapters",
            "adapters::roi",
            "USD value, LLM cost, hours & net ROI %",
        ),
        feat(
            30,
            "semantic-response-cache",
            "Tenant Response Cache",
            "Adapters",
            "adapters::cache",
            "TTL + LRU response cache & hit metrics",
        ),
        feat(
            31,
            "adapter-dryrun-diff",
            "Adapter Dry-Run Diff",
            "Adapters",
            "adapters::diff",
            "Before/after field mutation preview",
        ),
        feat(
            32,
            "adapter-latency-histograms",
            "Adapter Latency Histograms",
            "Adapters",
            "adapters::metrics",
            "Per-adapter P50/P95/P99 telemetry",
        ),
        feat(
            33,
            "a2a-v1-protocol-core",
            "A2A v1.0 Protocol Core",
            "A2A & Workflows",
            "a2a::models",
            "AgentCard, Task, Message & Artifacts",
        ),
        feat(
            34,
            "a2a-idempotent-task-store",
            "Idempotent A2A Task Store",
            "A2A & Workflows",
            "a2a::store",
            "messageId dedup, get, cancel & WAL",
        ),
        feat(
            35,
            "specialist-agent-fleet",
            "5 Specialist Agent Fleet",
            "A2A & Workflows",
            "a2a::agents",
            "Supervisor, Care, Research, Sales, Ops",
        ),
        feat(
            36,
            "multi-agent-delegation-router",
            "Delegation & Fan-Out Router",
            "A2A & Workflows",
            "a2a::router",
            "Intent routing, cycle guard & hop trace",
        ),
        feat(
            37,
            "durable-dag-workflow-engine",
            "Durable DAG Workflow Engine",
            "A2A & Workflows",
            "a2a::workflow",
            "Checkpointed DAG steps & resume",
        ),
        feat(
            38,
            "hitl-triage-approval-queue",
            "HITL Triage Queue",
            "A2A & Workflows",
            "a2a::hitl",
            "Approve, reject & diff inspection queue",
        ),
        feat(
            39,
            "live-agent-steering",
            "Live Agent Steering",
            "A2A & Workflows",
            "a2a::steering",
            "Pause & inject operator steer mid-flight",
        ),
        feat(
            40,
            "prompt-template-registry",
            "Prompt Template Registry",
            "A2A & Workflows",
            "a2a::prompts",
            "Versioned templates & rollback",
        ),
        feat(
            41,
            "agent-evals-harness",
            "Automated Agent Evals",
            "A2A & Workflows",
            "a2a::evals",
            "Groundedness, safety & latency scores",
        ),
        feat(
            42,
            "autonomous-playbooks-engine",
            "Autonomous Playbooks",
            "A2A & Workflows",
            "a2a::playbooks",
            "SLA, churn-save & VIP upsell triggers",
        ),
        feat(
            43,
            "multi-provider-llm-router",
            "Multi-Provider LLM Router",
            "A2A & Workflows",
            "a2a::llm_router",
            "Cost/latency fallback chain routing",
        ),
        feat(
            44,
            "nested-trace-waterfall",
            "Nested Trace Waterfall",
            "A2A & Workflows",
            "a2a::tracer",
            "Langfuse-style hierarchical span tree",
        ),
        feat(
            45,
            "a2a-sse-streaming",
            "A2A SSE Streaming",
            "A2A & Workflows",
            "a2a::sse",
            "message/stream Server-Sent Events",
        ),
        feat(
            46,
            "mcp-jsonrpc-core",
            "MCP 2025-03-26 JSON-RPC",
            "MCP & Voice",
            "mcp::protocol",
            "initialize, ping & capability negotiation",
        ),
        feat(
            47,
            "mcp-enterprise-data-tools",
            "12 Enterprise Data Tools",
            "MCP & Voice",
            "mcp::tools_data",
            "CRM, ERP, RAG, SQL & Helpdesk MCP tools",
        ),
        feat(
            48,
            "mcp-orchestration-control-tools",
            "14 Control & Intervention Tools",
            "MCP & Voice",
            "mcp::tools_ctrl",
            "Chatbot control over A2A/DAG/HITL/Voice",
        ),
        feat(
            49,
            "mcp-resources-prompts",
            "6 MCP Resources & 6 Prompts",
            "MCP & Voice",
            "mcp::resources",
            "Live system catalogs & prompt guides",
        ),
        feat(
            50,
            "mcp-dual-transports",
            "Dual MCP Stdio & HTTP",
            "MCP & Voice",
            "mcp::transport",
            "Stdio chatbot loop + Streamable HTTP",
        ),
    ]
}
