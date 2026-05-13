use crate::console::{AppEvent, EventBus};
use crate::executor::Executor;
use crate::scheduler::state_manager::TaskStateManager;
use crate::scheduler::task::TaskId;
use crate::scheduler::TaskStatus;
use crate::Logger;
use std::sync::mpsc::Sender;
use std::sync::Arc;

pub struct TaskExecutionContext {
    pub task_id: TaskId,
    pub task_name: String,
    pub executor: Arc<dyn Executor>,
    pub logger: Logger,
    pub event_bus: Option<EventBus>,
    pub state_manager: Arc<TaskStateManager>,
}

impl TaskExecutionContext {
    pub async fn update_status(&self, status: TaskStatus) {
        self.state_manager.update_status(&self.task_id, status);
    }

    pub async fn update_progress(&self, progress: u8, message: Option<String>) {
        self.state_manager.update_progress(&self.task_id, progress, message);
    }

    pub fn log_info(&self, msg: impl Into<String>) {
        let task_logger = self.logger.with_task(&self.task_id);
        task_logger.info(msg.into());
    }

    pub fn log_success(&self, msg: impl Into<String>) {
        let task_logger = self.logger.with_task(&self.task_id);
        task_logger.success(msg.into());
    }

    pub fn log_error(&self, msg: impl Into<String>) {
        let task_logger = self.logger.with_task(&self.task_id);
        task_logger.error(msg.into());
    }

    pub fn log_warning(&self, msg: impl Into<String>) {
        let task_logger = self.logger.with_task(&self.task_id);
        task_logger.warning(msg.into());
    }

    pub fn send_event(&self, event: AppEvent) {
        if let Some(event_bus) = &self.event_bus {
            if let Err(e) = event_bus.send(event.clone()) {
                self.log_error(format!("事件发送失败: {} - {:?}", e, event));
            }
        }
    }

    pub fn event_sender(&self) -> Option<&Sender<AppEvent>> {
        self.event_bus.as_ref().map(|eb| eb.sender())
    }
}
