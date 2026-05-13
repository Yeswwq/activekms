use crate::console::{AppEvent, send_event};
use crate::scheduler::task::TaskId;
use crate::scheduler::state::TaskState;
use dashmap::DashMap;
use std::sync::mpsc::Sender;
use std::sync::Arc;

#[derive(Clone)]
pub struct TaskStateManager {
    states: Arc<DashMap<TaskId, TaskState>>,
    event_sender: Option<Sender<AppEvent>>,
}

impl TaskStateManager {
    pub fn new() -> Self {
        Self {
            states: Arc::new(DashMap::new()),
            event_sender: None,
        }
    }

    pub fn with_event_sender(mut self, sender: Sender<AppEvent>) -> Self {
        self.event_sender = Some(sender);
        self
    }

    pub fn update_status(&self, task_id: &TaskId, status: crate::scheduler::TaskStatus) {
        if let Some(mut state) = self.states.get_mut(task_id) {
            state.update_status(status.clone());
        }

        if let Some(sender) = &self.event_sender {
            send_event(sender, AppEvent::TaskStatusUpdate {
                id: task_id.clone(),
                status,
            });
        }
    }

    pub fn update_progress(&self, task_id: &TaskId, progress: u8, message: Option<String>) {
        if let Some(mut state) = self.states.get_mut(task_id) {
            state.update_progress(progress, message);
        }
    }

    pub fn get_state(&self, task_id: &str) -> Option<TaskState> {
        self.states.get(task_id).map(|s| s.clone())
    }

    pub fn get_all_states(&self) -> Vec<TaskState> {
        self.states.iter().map(|entry| entry.value().clone()).collect()
    }

    pub fn insert_state(&self, task_id: TaskId, state: TaskState) {
        self.states.insert(task_id, state);
    }
}

impl Default for TaskStateManager {
    fn default() -> Self {
        Self::new()
    }
}
