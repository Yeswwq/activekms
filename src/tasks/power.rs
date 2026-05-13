use crate::Result;
use crate::executor::ExecutorType;
use crate::scheduler::task::{TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use crate::tasks::BusinessTask;
use async_trait::async_trait;

pub struct PowerTask {
    id: TaskId,
    name: String,
}

impl PowerTask {
    pub fn new() -> Self {
        Self {
            id: "power_config".to_string(),
            name: "电源配置".to_string(),
        }
    }

    async fn configure_power_schemes(&self, context: &TaskExecutionContext) -> Result<()> {
        #[cfg(windows)]
        {
            use crate::windows_server::configure_all_power_schemes;
            
            context.log_info("正在配置电源方案...");
            
            let result = configure_all_power_schemes()
                .map_err(|e| {
                    context.log_error(format!("电源方案配置失败: {}", e));
                    crate::ActiveKmsError::Other(format!("电源方案配置失败: {}", e))
                })?;
            
            if result.is_success() {
                context.log_success(format!("电源方案配置完成 ({})", result.format_duration()));
            } else {
                for error in &result.errors {
                    context.log_error(error.clone());
                }
            }
        }
        
        Ok(())
    }

    async fn disable_hibernation(&self, context: &TaskExecutionContext) -> Result<()> {
        #[cfg(windows)]
        {
            use crate::windows_server::disable_hibernation;
            
            context.log_info("正在禁用休眠...");
            
            let result = disable_hibernation()
                .map_err(|e| {
                    context.log_error(format!("禁用休眠失败: {}", e));
                    crate::ActiveKmsError::Other(format!("禁用休眠失败: {}", e))
                })?;
            
            if result.is_success() {
                context.log_success(format!("休眠已禁用 ({})", result.format_duration()));
            }
        }
        
        Ok(())
    }
}

impl Default for PowerTask {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl BusinessTask for PowerTask {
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
        vec!["kms_activation".to_string()]
    }

    fn executor_type(&self) -> ExecutorType {
        ExecutorType::WinApi
    }

    async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
        self.configure_power_schemes(context).await?;
        self.disable_hibernation(context).await?;
        Ok(())
    }
}
