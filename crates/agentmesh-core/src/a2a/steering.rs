//! Feature #39: Live Agent Steering & Mid-Flight Operator Takeover.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::a2a::hitl::{HitlQueue, TriageState};
use crate::a2a::workflow::{WorkflowEngine, WorkflowRun};
use crate::MeshResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteeringResult {
    pub workflow: WorkflowRun,
    pub hitl_synced: bool,
}

#[derive(Debug)]
pub struct SteeringController {
    workflows: Arc<WorkflowEngine>,
    hitl: Arc<HitlQueue>,
}

impl SteeringController {
    pub fn new(workflows: Arc<WorkflowEngine>, hitl: Arc<HitlQueue>) -> Self {
        Self { workflows, hitl }
    }

    pub fn steer_workflow(
        &self,
        run_id: &str,
        override_instruction: &str,
        related_hitl_id: Option<&str>,
    ) -> MeshResult<SteeringResult> {
        let workflow = self
            .workflows
            .inject_steer_and_resume(run_id, override_instruction)?;
        let hitl_synced = if let Some(hid) = related_hitl_id {
            self.hitl
                .decide(hid, TriageState::Steered, Some(override_instruction))
                .is_ok()
        } else {
            false
        };
        Ok(SteeringResult {
            workflow,
            hitl_synced,
        })
    }
}
