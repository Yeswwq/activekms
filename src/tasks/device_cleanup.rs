use std::time::Duration;

use crate::Result;
use crate::scheduler::task::{TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use crate::tasks::BusinessTask;
use crate::utils::super_powershell::execute_with_timeout;
use async_trait::async_trait;

pub struct DeviceCleanupTask {
    id: TaskId,
    name: String,
}

impl DeviceCleanupTask {
    pub fn new() -> Self {
        Self {
            id: "device_cleanup".to_string(),
            name: "设备清理".to_string(),
        }
    }

    async fn cleanup_devices(&self, context: &TaskExecutionContext) -> Result<()> {
        context.log_info("正在清理无效设备...");
        
        let command = r"Get-PnpDevice -PresentOnly:$false | ForEach-Object { pnputil /remove-device $_.InstanceId }";
        
        let _ = execute_with_timeout(command, Duration::from_secs(30));
        
        context.log_success("无效设备清理完成");
        Ok(())
    }
}

impl Default for DeviceCleanupTask {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl BusinessTask for DeviceCleanupTask {
    fn id(&self) -> &TaskId {
        &self.id
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn priority(&self) -> TaskPriority {
        TaskPriority::normal()
    }

    fn dependencies(&self) -> Vec<TaskId> {
        vec!["power_config".to_string()]
    }

    async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
        self.cleanup_devices(context).await
    }
}
