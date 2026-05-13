use crate::{ActiveKmsError, Result};
use crate::scheduler::task::{TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use crate::tasks::BusinessTask;
use async_trait::async_trait;

pub struct WifiCleanupTask {
    id: TaskId,
    name: String,
}

impl WifiCleanupTask {
    pub fn new() -> Self {
        Self {
            id: "wifi_cleanup".to_string(),
            name: "WiFi清理".to_string(),
        }
    }

    async fn cleanup_wifi_profiles(&self, context: &TaskExecutionContext) -> Result<()> {
        #[cfg(windows)]
        {
            use crate::windows_server::wlan::WifiManager;
            
            context.log_info("正在初始化WiFi管理器...");
            
            let manager = WifiManager::new()
                .map_err(|e| {
                    context.log_error(format!("无法初始化WiFi管理器: {}", e));
                    ActiveKmsError::Other(format!("无法初始化WiFi管理器: {}", e))
                })?;
            
            context.log_info("正在清理WiFi配置文件...");
            
            manager.cleanup_all_profiles()
                .map_err(|e| {
                    context.log_error(format!("WiFi配置清理失败: {}", e));
                    ActiveKmsError::Other(format!("WiFi配置清理失败: {}", e))
                })?;
            
            context.log_success("WiFi配置文件已清理");
        }
        
        Ok(())
    }
}

impl Default for WifiCleanupTask {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl BusinessTask for WifiCleanupTask {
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
        vec!["system_cleanup".to_string()]
    }

    async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
        self.cleanup_wifi_profiles(context).await
    }
}
