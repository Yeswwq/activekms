use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Pending,
    Queued,
    Running,
    Success,
    Failed(String),
    Cancelled,
    Retrying { attempt: u8 },
    Timeout,
    Skipped(String),
}

impl TaskStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            TaskStatus::Success | TaskStatus::Failed(_) | TaskStatus::Cancelled | TaskStatus::Timeout | TaskStatus::Skipped(_)
        )
    }

    pub fn is_success(&self) -> bool {
        matches!(self, TaskStatus::Success | TaskStatus::Skipped(_))
    }

    pub fn is_failed(&self) -> bool {
        matches!(self, TaskStatus::Failed(_))
    }
    
    pub fn is_skipped(&self) -> bool {
        matches!(self, TaskStatus::Skipped(_))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskState {
    pub task_id: String,
    pub status: TaskStatus,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub retry_count: u8,
    pub progress: u8,
    pub message: Option<String>,
}

impl TaskState {
    pub fn new(task_id: String) -> Self {
        Self {
            task_id,
            status: TaskStatus::Pending,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
            retry_count: 0,
            progress: 0,
            message: None,
        }
    }

    pub fn update_status(&mut self, status: TaskStatus) {
        match &status {
            TaskStatus::Running => {
                self.started_at = Some(Utc::now());
            }
            TaskStatus::Success | TaskStatus::Failed(_) | TaskStatus::Cancelled | TaskStatus::Timeout | TaskStatus::Skipped(_) => {
                self.completed_at = Some(Utc::now());
            }
            TaskStatus::Retrying { attempt } => {
                self.retry_count = *attempt;
            }
            _ => {}
        }
        self.status = status;
    }

    pub fn update_progress(&mut self, progress: u8, message: Option<String>) {
        self.progress = progress.min(100);
        self.message = message;
    }

    pub fn duration_seconds(&self) -> Option<i64> {
        match (self.started_at, self.completed_at) {
            (Some(start), Some(end)) => Some((end - start).num_seconds()),
            (Some(start), None) => Some((Utc::now() - start).num_seconds()),
            _ => None,
        }
    }
}
