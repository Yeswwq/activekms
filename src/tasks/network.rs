use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{ActiveKmsError, Result};
use crate::scheduler::task::{TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use crate::tasks::BusinessTask;
use crate::windows_server::wlan::WifiManager;
use async_trait::async_trait;

pub struct NetworkCheckTask {
    id: TaskId,
    name: String,
    skip_flag: Arc<AtomicBool>,
    wifi_skip_flag: Arc<AtomicBool>,
}

impl NetworkCheckTask {
    pub fn new(skip_flag: Arc<AtomicBool>, wifi_skip_flag: Arc<AtomicBool>) -> Self {
        Self {
            id: "network_check".to_string(),
            name: "网络检测".to_string(),
            skip_flag,
            wifi_skip_flag,
        }
    }

    fn execute_internal(&self, context: &TaskExecutionContext) -> Result<()> {
        let manager = WifiManager::new()
            .map_err(|e| ActiveKmsError::Other(format!("无法初始化网络管理器: {}", e)))?;

        context.log_info("正在检测网络类型...");
        let network_type = manager.get_network_type();
        context.log_info(format!("当前网络类型: {}", network_type.to_chinese()));

        if !network_type.has_network() {
            context.log_error("未检测到网络连接，跳过网络连通性检测");
            self.skip_flag.store(true, Ordering::Relaxed);
            
            let configs = manager.configs();
            if configs.is_empty() || configs.is_default() {
                context.log_error("WiFi未配置，跳过WiFi连接");
                self.wifi_skip_flag.store(true, Ordering::Relaxed);
            }
            
            return Ok(());
        }

        context.log_info("正在检测网络连通性（重试3次，间隔2秒）...");
        
        const MAX_RETRIES: usize = 3;
        const RETRY_DELAY_SECS: u64 = 2;
        
        for attempt in 0..MAX_RETRIES {
            if attempt > 0 {
                context.log_info(format!(
                    "等待 {} 秒后重试...",
                    RETRY_DELAY_SECS
                ));
                std::thread::sleep(std::time::Duration::from_secs(RETRY_DELAY_SECS));
            }
            
            context.log_info(format!(
                "网络连通性检测中 ({}/{})...",
                attempt + 1,
                MAX_RETRIES
            ));
            
            if let Some(sender) = context.event_sender() {
                match manager.check_network_full_with_log(sender) {
                    Ok(_) => {
                        context.log_success("网络连通性检测通过");
                        self.skip_flag.store(true, Ordering::Relaxed);
                        self.wifi_skip_flag.store(true, Ordering::Relaxed);
                        return Ok(());
                    }
                    Err(e) => {
                        context.log_error(format!(
                            "第 {} 次网络连通性检测失败: {}",
                            attempt + 1,
                            e
                        ));
                    }
                }
            }
        }
        
        context.log_error("网络连通性检测失败，已重试3次");
        
        let configs = manager.configs();
        if configs.is_empty() || configs.is_default() {
            context.log_error("WiFi未配置，跳过WiFi连接");
            self.wifi_skip_flag.store(true, Ordering::Relaxed);
        }
        
        Ok(())
    }
}

#[async_trait]
impl BusinessTask for NetworkCheckTask {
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
        vec![]
    }

    async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
        self.execute_internal(context)
    }
}
