//! Unified AgentMeshRuntime — Wiring All 50 Enterprise Features into One Cohesive Engine.

use std::sync::Arc;

use serde_json::json;

use crate::a2a::{
    agents::SpecialistFleet, hitl::HitlQueue, llm_router::LlmRouter, playbooks::PlaybookEngine,
    prompts::PromptRegistry, router::DelegationRouter, sse::A2AServer,
    steering::SteeringController, store::A2ATaskStore, tracer::TraceCollector,
    workflow::WorkflowEngine,
};
use crate::adapters::{
    cache::TenantResponseCache,
    crm::CrmAdapter,
    erp::ErpAdapter,
    helpdesk::HelpdeskAdapter,
    metrics::AdapterTelemetry,
    notifier::NotifierAdapter,
    openapi::OpenApiHttpAdapter,
    rag::HybridRagAdapter,
    roi::RoiAnalyticsAdapter,
    sdk::{AdapterRegistry, EnterpriseAdapter},
    sql_sandbox::SqlSandboxAdapter,
};
use crate::governance::{
    apikeys::ApiKeyManager, audit::AuditLedger, compliance::ResidencyPolicy, dlq::DeadLetterQueue,
    finops::FinOpsLedger, firewall::PromptFirewall, ratelimit::RateLimiter,
    resilience::CircuitBreakerRegistry,
};
use crate::kernel::{
    config::{ConfigManager, MeshConfig},
    event_bus::EventBus,
    health::HealthController,
    registry::CapabilityRegistry,
    tenant::TenantContext,
    vault::SecretVault,
    wal::WalStore,
};
use crate::mcp::{
    inspector::McpInspector, subscriptions::SubscriptionRegistry, tools_ctrl::ControlToolsContext,
    tools_data::DataToolsContext, transport::McpServer,
};
use crate::voice::{archive::CallArchive, pipeline::VoiceGateway};
use crate::workspace::{fashion_docs, WorkspaceStore};
use crate::MeshResult;

#[derive(Clone)]
pub struct AgentMeshRuntime {
    pub config: Arc<ConfigManager>,
    pub default_tenant: TenantContext,
    pub wal: Arc<WalStore>,
    pub vault: Arc<SecretVault>,
    pub events: Arc<EventBus>,
    pub registry: Arc<CapabilityRegistry>,
    pub health: Arc<HealthController>,
    pub rate_limiter: Arc<RateLimiter>,
    pub breakers: Arc<CircuitBreakerRegistry>,
    pub dlq: Arc<DeadLetterQueue>,
    pub finops: Arc<FinOpsLedger>,
    pub audit: Arc<AuditLedger>,
    pub api_keys: Arc<ApiKeyManager>,
    pub compliance: ResidencyPolicy,
    pub adapters: Arc<AdapterRegistry>,
    pub crm: Arc<CrmAdapter>,
    pub erp: Arc<ErpAdapter>,
    pub rag: Arc<HybridRagAdapter>,
    pub openapi: Arc<OpenApiHttpAdapter>,
    pub sql: Arc<SqlSandboxAdapter>,
    pub notifier: Arc<NotifierAdapter>,
    pub helpdesk: Arc<HelpdeskAdapter>,
    pub roi: Arc<RoiAnalyticsAdapter>,
    pub cache: Arc<TenantResponseCache>,
    pub adapter_telemetry: Arc<AdapterTelemetry>,
    pub a2a: Arc<A2AServer>,
    pub workflows: Arc<WorkflowEngine>,
    pub hitl: Arc<HitlQueue>,
    pub steering: Arc<SteeringController>,
    pub prompts: Arc<PromptRegistry>,
    pub playbooks: Arc<PlaybookEngine>,
    pub llm_router: Arc<LlmRouter>,
    pub tracer: Arc<TraceCollector>,
    pub mcp: Arc<McpServer>,
    pub voice: Arc<VoiceGateway>,
    pub call_archive: Arc<CallArchive>,
    pub workspace: Arc<WorkspaceStore>,
}

impl std::fmt::Debug for AgentMeshRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentMeshRuntime")
            .field("tenant", &self.default_tenant.tenant_id)
            .field("features", &self.registry.enabled_count())
            .finish()
    }
}

impl AgentMeshRuntime {
    pub fn build(cfg: MeshConfig) -> MeshResult<Self> {
        let wal = if let Some(ref dir) = cfg.data_dir {
            Arc::new(WalStore::open(dir)?)
        } else {
            Arc::new(WalStore::in_memory())
        };
        let default_tenant = TenantContext {
            tenant_id: cfg.default_tenant_id.clone(),
            ..TenantContext::enterprise_default()
        };
        let vault = Arc::new(SecretVault::from_passphrase(&cfg.vault_passphrase));
        let events = Arc::new(EventBus::new(128, 256));
        let registry = Arc::new(CapabilityRegistry::with_enterprise_catalog());
        let health = Arc::new(HealthController::new());
        let rate_limiter = Arc::new(RateLimiter::per_minute(default_tenant.quotas.max_rpm));
        let breakers = Arc::new(CircuitBreakerRegistry::new(3, 30_000));
        let dlq = Arc::new(DeadLetterQueue::new());
        let finops = Arc::new(FinOpsLedger::new());
        let audit = Arc::new(AuditLedger::new(wal.clone()));
        let api_keys = Arc::new(ApiKeyManager::open(cfg.data_dir.as_deref()));

        let crm = Arc::new(CrmAdapter::new_seeded());
        let erp = Arc::new(ErpAdapter::new_seeded());
        let rag = Arc::new(HybridRagAdapter::new_seeded());
        let workspace = Arc::new(WorkspaceStore::with_vault(
            cfg.data_dir.as_deref(),
            vault.clone(),
        ));
        if let Some(persisted_docs) = workspace.load_persisted_kb_docs() {
            rag.replace_tenant_docs(&default_tenant.tenant_id, persisted_docs);
        } else {
            for doc in fashion_docs(&default_tenant.tenant_id) {
                rag.ingest(doc);
            }
        }
        let openapi = Arc::new(OpenApiHttpAdapter::new(
            cfg.allow_outbound_domains.clone(),
            breakers.clone(),
        ));
        let sql = Arc::new(SqlSandboxAdapter::new(crm.clone(), erp.clone()));
        let notifier = Arc::new(NotifierAdapter::default());
        let helpdesk = Arc::new(HelpdeskAdapter::new_seeded());
        let roi = Arc::new(RoiAnalyticsAdapter::new());
        let cache = Arc::new(TenantResponseCache::new(300, 256));
        let adapter_telemetry = Arc::new(AdapterTelemetry::new());

        let adapters = Arc::new(AdapterRegistry::new());
        for a in [
            crm.clone() as Arc<dyn EnterpriseAdapter>,
            erp.clone(),
            rag.clone(),
            openapi.clone(),
            sql.clone(),
            notifier.clone(),
            helpdesk.clone(),
            roi.clone(),
        ] {
            adapters.register(a);
        }

        let fleet = SpecialistFleet {
            crm: crm.clone(),
            erp: erp.clone(),
            rag: rag.clone(),
            helpdesk: helpdesk.clone(),
            roi: roi.clone(),
            audit: audit.clone(),
        };
        let task_store = Arc::new(A2ATaskStore::new(wal.clone()));
        let router = Arc::new(DelegationRouter {
            fleet,
            store: task_store,
            firewall: PromptFirewall::default(),
            finops: finops.clone(),
            events: events.clone(),
            max_hops: cfg.max_delegation_hops,
        });
        let tracer = Arc::new(TraceCollector::default());
        let a2a = Arc::new(A2AServer {
            router: router.clone(),
            tracer: tracer.clone(),
        });
        let workflows = Arc::new(WorkflowEngine::new(wal.clone(), events.clone()));
        let hitl = Arc::new(HitlQueue::open(cfg.data_dir.as_deref(), cfg.demo_mode));
        let steering = Arc::new(SteeringController::new(workflows.clone(), hitl.clone()));

        let mcp = Arc::new(McpServer {
            data_ctx: DataToolsContext {
                crm: crm.clone(),
                erp: erp.clone(),
                rag: rag.clone(),
                sql: sql.clone(),
                helpdesk: helpdesk.clone(),
                notifier: notifier.clone(),
            },
            ctrl_ctx: ControlToolsContext {
                router: router.clone(),
                workflows: workflows.clone(),
                hitl: hitl.clone(),
                steering: steering.clone(),
                audit: audit.clone(),
                roi: roi.clone(),
                registry: registry.clone(),
                adapters: adapters.clone(),
            },
            inspector: Arc::new(McpInspector::default()),
            subscriptions: Arc::new(SubscriptionRegistry::new()),
            workspace: Some(workspace.clone()),
        });

        let voice = Arc::new(VoiceGateway::new(router, events.clone()));
        let call_archive = Arc::new(CallArchive::new(helpdesk.clone()));
        let demo_mode = cfg.demo_mode;
        let config_mgr = Arc::new(ConfigManager::new(cfg)?);

        let rt = Self {
            config: config_mgr,
            default_tenant,
            wal,
            vault,
            events,
            registry,
            health,
            rate_limiter,
            breakers,
            dlq,
            finops,
            audit,
            api_keys,
            compliance: ResidencyPolicy::default(),
            adapters,
            crm,
            erp,
            rag,
            openapi,
            sql,
            notifier,
            helpdesk,
            roi,
            cache,
            adapter_telemetry,
            a2a,
            workflows,
            hitl,
            steering,
            prompts: Arc::new(PromptRegistry::new_seeded()),
            playbooks: Arc::new(PlaybookEngine::new_seeded()),
            llm_router: Arc::new(LlmRouter::new_default()),
            tracer,
            mcp,
            voice,
            call_archive,
            workspace,
        };
        if demo_mode {
            rt.seed_demo_data();
        }
        Ok(rt)
    }

    pub fn seed_demo_data(&self) {
        let _ = self
            .vault
            .put("crm_bearer_prod", "am_demo_vault_sealed_9812");
        self.adapter_telemetry.record("crm", 4, true);
        self.adapter_telemetry.record("crm", 7, true);
        self.adapter_telemetry.record("erp", 6, true);
        self.adapter_telemetry.record("knowledge_rag", 9, true);
        self.adapter_telemetry.record("sql_sandbox", 3, true);

        let _ = self.a2a.handle_jsonrpc(
            &self.default_tenant,
            &json!({
                "jsonrpc": "2.0",
                "id": "demo-init",
                "method": "message/send",
                "params": {
                    "message": {
                        "messageId": "demo-seed-1",
                        "role": "ROLE_USER",
                        "parts": [{ "text": "Check order ORD-1001 SLA policy and recommend Nova Retail Enterprise upgrade" }]
                    }
                }
            }),
        );
        let _ = self.workflows.start_enterprise_playbook(
            &self.default_tenant.tenant_id,
            "sla-credit-mitigation",
            Some(2),
        );
        let _ = self.workflows.start_enterprise_playbook(
            &self.default_tenant.tenant_id,
            "vip-enterprise-expansion",
            None,
        );
        let _ = self.voice.process_turn(
            &self.default_tenant,
            "voice-demo-01",
            "Check order ORD-1001 status and Nova Retail SLA policy.",
            None,
        );
        self.mcp.inspector.record(
            "CtoAdmin",
            "tools/call",
            "erp_lookup_order",
            json!({ "order_id": "ORD-1001" }),
            true,
            4,
        );
        self.mcp.inspector.record(
            "OpsCopilot",
            "tools/call",
            "rag_hybrid_search",
            json!({ "query": "SLA credit 12h delay" }),
            true,
            8,
        );
    }
}
