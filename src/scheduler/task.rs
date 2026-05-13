use serde::{Deserialize, Serialize};
use std::time::Duration;

pub type TaskId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TaskPriority(pub u8);

impl Default for TaskPriority {
    fn default() -> Self {
        Self(5)
    }
}

impl TaskPriority {
    pub fn low() -> Self {
        Self(1)
    }

    pub fn normal() -> Self {
        Self(5)
    }

    pub fn high() -> Self {
        Self(8)
    }

    pub fn critical() -> Self {
        Self(10)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub name: String,
    pub description: Option<String>,
    pub priority: TaskPriority,
    pub dependencies: Vec<TaskId>,
    pub timeout: Option<Duration>,
    pub max_retries: u8,
    pub retry_delay: Duration,
    pub tags: Vec<String>,
    pub metadata: serde_json::Value,
}

impl Task {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: None,
            priority: TaskPriority::default(),
            dependencies: Vec::new(),
            timeout: None,
            max_retries: 0,
            retry_delay: Duration::from_secs(1),
            tags: Vec::new(),
            metadata: serde_json::Value::Null,
        }
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_priority(mut self, priority: TaskPriority) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_dependency(mut self, task_id: impl Into<String>) -> Self {
        self.dependencies.push(task_id.into());
        self
    }

    pub fn with_dependencies(mut self, dependencies: Vec<TaskId>) -> Self {
        self.dependencies = dependencies;
        self
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    pub fn with_retry(mut self, max_retries: u8, retry_delay: Duration) -> Self {
        self.max_retries = max_retries;
        self.retry_delay = retry_delay;
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }

    pub fn with_metadata(mut self, metadata: serde_json::Value) -> Self {
        self.metadata = metadata;
        self
    }
}
