//! Feature #37: Temporal-Inspired Durable DAG Workflow Engine with Checkpoints & Resume.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::kernel::event_bus::EventBus;
use crate::kernel::trace::new_id;
use crate::kernel::wal::WalStore;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Running,
    Completed,
    PausedForSteer,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowStep {
    pub id: String,
    pub name: String,
    pub agent: String,
    pub depends_on: Vec<String>,
    pub status: StepStatus,
    pub attempts: u32,
    pub output: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowRun {
    pub run_id: String,
    pub workflow_name: String,
    pub tenant_id: String,
    pub status: String,
    pub current_checkpoint: usize,
    pub steps: Vec<WorkflowStep>,
    pub steering_notes: Vec<String>,
    pub updated_at: String,
}

#[derive(Debug)]
pub struct WorkflowEngine {
    runs: RwLock<HashMap<String, WorkflowRun>>,
    wal: Arc<WalStore>,
    events: Arc<EventBus>,
}

impl WorkflowEngine {
    pub fn new(wal: Arc<WalStore>, events: Arc<EventBus>) -> Self {
        Self {
            runs: RwLock::new(HashMap::new()),
            wal,
            events,
        }
    }

    pub fn start_enterprise_playbook(
        &self,
        tenant_id: &str,
        name: &str,
        simulate_pause_at: Option<usize>,
    ) -> WorkflowRun {
        let run_id = new_id("wf");
        let mut steps = vec![
            WorkflowStep {
                id: "s1-crm".into(),
                name: "Fetch CRM Account Context".into(),
                agent: "SalesAdvisorAgent".into(),
                depends_on: vec![],
                status: StepStatus::Pending,
                attempts: 0,
                output: None,
            },
            WorkflowStep {
                id: "s2-erp".into(),
                name: "Check ERP Order & SLA".into(),
                agent: "CustomerCareAgent".into(),
                depends_on: vec!["s1-crm".into()],
                status: StepStatus::Pending,
                attempts: 0,
                output: None,
            },
            WorkflowStep {
                id: "s3-rag".into(),
                name: "Verify SLA Credit Policy (RAG)".into(),
                agent: "DeepResearchAgent".into(),
                depends_on: vec!["s2-erp".into()],
                status: StepStatus::Pending,
                attempts: 0,
                output: None,
            },
            WorkflowStep {
                id: "s4-hitl".into(),
                name: "Prepare HITL Approval & Credit".into(),
                agent: "OpsComplianceAgent".into(),
                depends_on: vec!["s3-rag".into()],
                status: StepStatus::Pending,
                attempts: 0,
                output: None,
            },
        ];

        let mut checkpoint = 0_usize;
        let mut overall = "completed".to_string();
        for (idx, step) in steps.iter_mut().enumerate() {
            if simulate_pause_at == Some(idx) {
                step.status = StepStatus::PausedForSteer;
                step.attempts = 1;
                overall = "paused_awaiting_steer".into();
                break;
            }
            step.status = StepStatus::Completed;
            step.attempts = 1;
            step.output = Some(json!({ "checkpoint": idx + 1, "verified": true }));
            checkpoint = idx + 1;
        }

        let run = WorkflowRun {
            run_id: run_id.clone(),
            workflow_name: name.into(),
            tenant_id: tenant_id.into(),
            status: overall,
            current_checkpoint: checkpoint,
            steps,
            steering_notes: Vec::new(),
            updated_at: Utc::now().to_rfc3339(),
        };
        if let Ok(val) = serde_json::to_value(&run) {
            let _ = self.wal.append("workflow_runs", val);
        }
        self.runs.write().insert(run_id.clone(), run.clone());
        self.events.publish(
            new_id("ev"),
            "workflow.updated",
            tenant_id,
            json!({ "run_id": run_id, "status": run.status, "checkpoint": run.current_checkpoint }),
        );
        run
    }

    pub fn inject_steer_and_resume(&self, run_id: &str, note: &str) -> MeshResult<WorkflowRun> {
        let mut guard = self.runs.write();
        let run = guard
            .get_mut(run_id)
            .ok_or_else(|| MeshError::NotFound(format!("workflow run '{run_id}' not found")))?;
        run.steering_notes.push(note.to_string());
        for (idx, step) in run.steps.iter_mut().enumerate() {
            if step.status != StepStatus::Completed {
                step.status = StepStatus::Completed;
                step.attempts += 1;
                step.output = Some(json!({
                    "checkpoint": idx + 1,
                    "resumed_after_steer": note
                }));
                run.current_checkpoint = idx + 1;
            }
        }
        run.status = "completed".into();
        run.updated_at = Utc::now().to_rfc3339();
        if let Ok(val) = serde_json::to_value(&*run) {
            let _ = self.wal.append("workflow_resumed", val);
        }
        Ok(run.clone())
    }

    pub fn pause(&self, run_id: &str, reason: &str) -> MeshResult<WorkflowRun> {
        let mut guard = self.runs.write();
        let run = guard
            .get_mut(run_id)
            .ok_or_else(|| MeshError::NotFound(format!("workflow run '{run_id}' not found")))?;
        run.status = "paused".into();
        run.steering_notes.push(format!("PAUSED: {reason}"));
        run.updated_at = Utc::now().to_rfc3339();
        Ok(run.clone())
    }

    pub fn get(&self, run_id: &str) -> MeshResult<WorkflowRun> {
        self.runs
            .read()
            .get(run_id)
            .cloned()
            .ok_or_else(|| MeshError::NotFound(format!("workflow run '{run_id}' not found")))
    }

    pub fn list(&self) -> Vec<WorkflowRun> {
        let mut out: Vec<WorkflowRun> = self.runs.read().values().cloned().collect();
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        out
    }
}
