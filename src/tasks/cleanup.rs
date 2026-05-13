use crate::{ActiveKmsError, Result};
use crate::scheduler::task::{TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use crate::tasks::BusinessTask;
use crate::windows_server::SystemCleaner;
use async_trait::async_trait;

pub struct SystemCleanupTask {
    id: TaskId,
    name: String,
}

impl SystemCleanupTask {
    pub fn new() -> Self {
        Self {
            id: "system_cleanup".to_string(),
            name: "系统清理".to_string(),
        }
    }

    async fn cleanup_system(&self, context: &TaskExecutionContext) -> Result<()> {
        let cleaner = SystemCleaner::new();
        
        if let Some(sender) = context.event_sender() {
            context.log_info("正在清理事件日志...");
            cleaner.clear_event_logs(sender)
                .map_err(|e| {
                    context.log_error(format!("清理事件日志失败: {}", e));
                    ActiveKmsError::Other(format!("清理事件日志失败: {}", e))
                })?;
            
            context.log_info("正在清理临时文件...");
            cleaner.clear_temp_files(sender)
                .map_err(|e| {
                    context.log_error(format!("清理临时文件失败: {}", e));
                    ActiveKmsError::Other(format!("清理临时文件失败: {}", e))
                })?;
            
            context.log_info("正在清空回收站...");
            cleaner.clear_recycle_bin(sender)
                .map_err(|e| {
                    context.log_error(format!("清空回收站失败: {}", e));
                    ActiveKmsError::Other(format!("清空回收站失败: {}", e))
                })?;
        }
        
        context.log_success("系统清理完成");
        Ok(())
    }
}

impl Default for SystemCleanupTask {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl BusinessTask for SystemCleanupTask {
    fn id(&self) -> &TaskId {
        &self.id
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn priority(&self) -> TaskPriority {
        TaskPriority::low()
    }

    fn dependencies(&self) -> Vec<TaskId> {
        vec!["audio_test".to_string()]
    }

    async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
        self.cleanup_system(context).await
    }
}
