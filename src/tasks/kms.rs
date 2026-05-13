use std::time::Duration;

use crate::console::{AppEvent, SystemInfo};
use crate::{ActiveKmsError, Result};
use crate::scheduler::task::{Task, TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use crate::tasks::BusinessTask;
use crate::windows_server::kms::KmsActivator;
use crate::windows_server::activation::ActivationManager;
use crate::utils::winapi::ProcessLauncher;
use async_trait::async_trait;

pub struct KmsTask {
    id: TaskId,
    name: String,
    activator: KmsActivator,
}

impl KmsTask {
    pub fn new() -> Self {
        Self {
            id: "kms_activation".to_string(),
            name: "KMS激活".to_string(),
            activator: KmsActivator::new(),
        }
    }

    async fn update_system_info(&self, context: &TaskExecutionContext) {
        context.log_info("正在重新检测激活状态...");
        
        #[cfg(windows)]
        {
            let sender_clone = context.event_sender().cloned();
            
            let result = tokio::time::timeout(
                std::time::Duration::from_secs(10),
                tokio::task::spawn_blocking(move || {
                    let mut system_info = SystemInfo::default();
                    
                    if let Ok(product_name) = ActivationManager::get_friendly_product_name() {
                        system_info.product_name = product_name;
                    }
                    
                    if let Ok(activation_info) = ActivationManager::get_activation_status() {
                        system_info.activation_status = activation_info.format_status();
                        system_info.is_activated = activation_info.is_activated();
                        system_info.activation_type = activation_info.format_activation_type();
                    }
                    
                    system_info
                })
            ).await;
            
            match result {
                Ok(Ok(system_info)) => {
                    if let Some(sender) = sender_clone {
                        if let Err(e) = sender.send(AppEvent::UpdateSystemInfo(system_info)) {
                            context.log_error(format!("更新系统信息失败: {}", e));
                        } else {
                            context.log_success("激活状态已更新");
                        }
                    }
                }
                Ok(Err(e)) => {
                    context.log_error(format!("获取激活状态失败: {}", e));
                }
                Err(_) => {
                    context.log_error("获取激活状态超时（10秒）");
                }
            }
        }
        
        #[cfg(not(windows))]
        {
            context.log_error("非Windows平台，无法更新激活状态");
        }
    }

    async fn extract_and_activate(&self, context: &TaskExecutionContext) -> Result<()> {
        context.log_info("正在提取KMS激活工具...");
        
        let temp_dir = std::env::temp_dir();
        
        let temp_path = self.activator.extract_kms_tool(&temp_dir)
            .map_err(|e| {
                context.log_error(format!("KMS工具提取失败: {}", e));
                ActiveKmsError::Other(format!("KMS工具提取失败: {}", e))
            })?;
        
        context.log_success("KMS工具提取成功");
        context.log_info("正在执行KMS激活...");
        
        let kms_path = temp_path.to_string_lossy().to_string();
        
        let result = self.activator.activate_with_default_timeout(&kms_path);
        
        match &result {
            Ok(kms_result) => {
                if kms_result.timed_out {
                    context.log_warning(format!("KMS激活执行超时: {:?}", kms_result.duration));
                } else {
                    context.log_info(format!("KMS激活执行耗时: {:?}", kms_result.duration));
                }
                
                if !kms_result.output.is_empty() {
                    for line in kms_result.output.lines().take(5) {
                        context.log_info(format!("[KMS] {}", line));
                    }
                }
            }
            Err(e) => {
                context.log_error(format!("KMS激活执行错误: {}", e));
            }
        }
        
        drop(temp_path);
        
        match result {
            Ok(kms_result) => {
                if kms_result.success {
                    context.log_success("KMS激活成功");
                    self.update_system_info(context).await;
                    Ok(())
                } else if kms_result.timed_out {
                    Err(ActiveKmsError::Other("KMS激活超时".to_string()))
                } else {
                    Err(ActiveKmsError::Other(format!("KMS激活失败: {}", kms_result.output)))
                }
            }
            Err(e) => {
                Err(ActiveKmsError::Other(format!("KMS激活失败: {}", e)))
            }
        }
    }

    async fn open_management_tools(&self, context: &TaskExecutionContext) -> Result<()> {
        context.log_info("正在打开管理工具...");
        
        let tools: [(&str, &str); 3] = [
            ("磁盘管理器", "diskmgmt.msc"),
            ("设备管理器", "devmgmt.msc"),
            ("任务管理器", "taskmgr"),
        ];
        
        for (tool_name, exe_name) in tools {
            let _ = ProcessLauncher::run_executable(exe_name, None);
            context.log_info(format!("已打开: {}", tool_name));
        }
        
        context.log_success("管理工具已打开");
        Ok(())
    }
}

impl Default for KmsTask {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl BusinessTask for KmsTask {
    fn id(&self) -> &TaskId {
        &self.id
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn priority(&self) -> TaskPriority {
        TaskPriority::high()
    }

    fn dependencies(&self) -> Vec<TaskId> {
        vec!["wifi_connect".to_string()]
    }

    async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
        self.extract_and_activate(context).await?;
        self.open_management_tools(context).await?;
        Ok(())
    }
    
    fn to_task(&self) -> Task {
        Task::new(self.id().clone(), self.name())
            .with_priority(self.priority())
            .with_dependencies(self.dependencies())
            .with_timeout(Duration::from_secs(60))
    }
}
