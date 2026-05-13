pub mod kms;
pub mod power;
pub mod wifi;
pub mod cleanup;
pub mod audio;
pub mod network;
pub mod wifi_connect;
pub mod device_cleanup;

pub use kms::KmsTask;
pub use power::PowerTask;
pub use wifi::WifiCleanupTask;
pub use cleanup::SystemCleanupTask;
pub use audio::AudioTask;
pub use network::NetworkCheckTask;
pub use wifi_connect::WifiConnectTask;
pub use device_cleanup::DeviceCleanupTask;

use crate::Result;
use crate::executor::ExecutorType;
use crate::scheduler::task::{Task, TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use async_trait::async_trait;
use std::sync::mpsc::Sender;
use crate::console::AppEvent;

#[async_trait]
pub trait BusinessTask: Send + Sync {
    fn id(&self) -> &TaskId;
    fn name(&self) -> &str;
    fn priority(&self) -> TaskPriority;
    fn dependencies(&self) -> Vec<TaskId>;
    
    fn executor_type(&self) -> ExecutorType {
        ExecutorType::PowerShell
    }
    
    async fn execute(&self, context: &TaskExecutionContext) -> Result<()>;
    
    fn to_task(&self) -> Task {
        Task::new(self.id().clone(), self.name())
            .with_priority(self.priority())
            .with_dependencies(self.dependencies())
    }
    
    fn set_event_sender(&mut self, _sender: Sender<AppEvent>) {}
}

pub fn create_default_tasks() -> Vec<Box<dyn BusinessTask>> {
    vec![
        Box::new(KmsTask::new()),
        Box::new(PowerTask::new()),
        Box::new(DeviceCleanupTask::new()),
        Box::new(AudioTask::new()),
        Box::new(SystemCleanupTask::new()),
        Box::new(WifiCleanupTask::new()),
    ]
}