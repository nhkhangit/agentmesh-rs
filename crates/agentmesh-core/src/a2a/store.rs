//! Feature #34: Idempotent A2A Task Store (messageId Deduplication & WAL Persistence).

use std::collections::HashMap;
use std::sync::Arc;

use chrono::Utc;
use parking_lot::RwLock;

use crate::a2a::models::{AgentTask, TaskState};
use crate::kernel::wal::WalStore;
use crate::{MeshError, MeshResult};

#[derive(Debug)]
pub struct A2ATaskStore {
    tasks: RwLock<HashMap<String, AgentTask>>,
    idempotency: RwLock<HashMap<String, String>>,
    wal: Arc<WalStore>,
}

impl A2ATaskStore {
    pub fn new(wal: Arc<WalStore>) -> Self {
        Self {
            tasks: RwLock::new(HashMap::new()),
            idempotency: RwLock::new(HashMap::new()),
            wal,
        }
    }

    pub fn lookup_idempotent(&self, tenant_id: &str, message_id: &str) -> Option<AgentTask> {
        let key = format!("{tenant_id}::{message_id}");
        let tid = self.idempotency.read().get(&key).cloned()?;
        self.tasks.read().get(&tid).cloned()
    }

    pub fn save(&self, task: AgentTask, message_id: Option<&str>) {
        if let Some(mid) = message_id {
            if !mid.trim().is_empty() {
                let key = format!("{}::{mid}", task.tenant_id);
                self.idempotency.write().insert(key, task.id.clone());
            }
        }
        if let Ok(val) = serde_json::to_value(&task) {
            let _ = self.wal.append("a2a_tasks", val);
        }
        self.tasks.write().insert(task.id.clone(), task);
    }

    pub fn get(&self, task_id: &str) -> MeshResult<AgentTask> {
        self.tasks
            .read()
            .get(task_id)
            .cloned()
            .ok_or_else(|| MeshError::NotFound(format!("A2A task '{task_id}' not found")))
    }

    pub fn cancel(&self, task_id: &str) -> MeshResult<AgentTask> {
        let mut guard = self.tasks.write();
        let task = guard
            .get_mut(task_id)
            .ok_or_else(|| MeshError::NotFound(format!("A2A task '{task_id}' not found")))?;
        task.state = TaskState::Canceled;
        task.updated_at = Utc::now().to_rfc3339();
        Ok(task.clone())
    }

    pub fn list_recent(&self, tenant_id: &str, limit: usize) -> Vec<AgentTask> {
        let mut list: Vec<AgentTask> = self
            .tasks
            .read()
            .values()
            .filter(|t| t.tenant_id == tenant_id)
            .cloned()
            .collect();
        list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        list.truncate(limit);
        list
    }
}
