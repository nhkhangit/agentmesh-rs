//! Feature #33: A2A v1.0 Protocol Core Models (AgentCard, Task, Message, Artifact, JSON-RPC).

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportedInterface {
    pub url: String,
    pub protocol_binding: String,
    pub protocol_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDescriptor {
    pub id: String,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCard {
    pub name: String,
    pub description: String,
    pub version: String,
    pub supported_interfaces: Vec<SupportedInterface>,
    pub skills: Vec<SkillDescriptor>,
    pub capabilities: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskState {
    #[serde(rename = "TASK_STATE_SUBMITTED")]
    Submitted,
    #[serde(rename = "TASK_STATE_WORKING")]
    Working,
    #[serde(rename = "TASK_STATE_INPUT_REQUIRED")]
    InputRequired,
    #[serde(rename = "TASK_STATE_COMPLETED")]
    Completed,
    #[serde(rename = "TASK_STATE_CANCELED")]
    Canceled,
    #[serde(rename = "TASK_STATE_FAILED")]
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessagePart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct A2AMessage {
    #[serde(default)]
    pub message_id: Option<String>,
    pub role: String,
    pub parts: Vec<MessagePart>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    pub artifact_id: String,
    pub name: String,
    pub parts: Vec<MessagePart>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelegationHop {
    pub from_agent: String,
    pub to_agent: String,
    pub skill_id: String,
    pub mcp_tools_used: Vec<String>,
    pub latency_ms: u64,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTask {
    pub id: String,
    pub context_id: String,
    pub tenant_id: String,
    pub state: TaskState,
    pub history: Vec<A2AMessage>,
    pub artifacts: Vec<Artifact>,
    pub metadata: Value,
    pub updated_at: String,
}

pub fn default_agent_card(base_url: &str) -> AgentCard {
    let url = base_url.trim_end_matches('/');
    AgentCard {
        name: "AgentMesh Enterprise Supervisor".into(),
        description:
            "Multi-agent A2A v1.0 fabric connecting CRM, ERP, Hybrid RAG, Voice AI, and Governance"
                .into(),
        version: crate::VERSION.into(),
        supported_interfaces: vec![SupportedInterface {
            url: format!("{url}/a2a/jsonrpc"),
            protocol_binding: "JSONRPC".into(),
            protocol_version: "1.0".into(),
        }],
        skills: vec![
            SkillDescriptor {
                id: "customer-care".into(),
                name: "Customer Care & SLA Triage".into(),
                description: "Inspect orders, inventory, SLA status, and escalate P1 tickets"
                    .into(),
                tags: vec!["crm".into(), "erp".into(), "helpdesk".into()],
            },
            SkillDescriptor {
                id: "deep-research".into(),
                name: "Enterprise Policy & RAG Research".into(),
                description: "ACL-isolated Hybrid RAG research with verified source citations"
                    .into(),
                tags: vec!["rag".into(), "compliance".into()],
            },
            SkillDescriptor {
                id: "sales-advisory".into(),
                name: "Consultative Sales & ROI Advisory".into(),
                description: "Account tier analysis, upsell qualification, and ROI projection"
                    .into(),
                tags: vec!["crm".into(), "roi".into()],
            },
            SkillDescriptor {
                id: "ops-compliance".into(),
                name: "Governance, FinOps & Audit Compliance".into(),
                description: "Audit verification, PII check, and policy guardrails".into(),
                tags: vec!["security".into(), "audit".into()],
            },
            SkillDescriptor {
                id: "supervisor-orchestration".into(),
                name: "Supervisor Multi-Agent Fan-Out".into(),
                description: "Coordinates specialist agents with bounded cycle-safe delegation"
                    .into(),
                tags: vec!["a2a".into(), "orchestration".into()],
            },
        ],
        capabilities: serde_json::json!({
            "streaming": true,
            "pushNotifications": true,
            "stateTransitionHistory": true
        }),
    }
}
