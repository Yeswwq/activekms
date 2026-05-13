use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::{ActiveKmsError, Result};
use crate::scheduler::task::{Task, TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use crate::tasks::BusinessTask;
use crate::windows_server::wlan::{WifiManager, NetworkType};
use async_trait::async_trait;

pub struct WifiConnectTask {
    id: TaskId,
    name: String,
    network_skip_flag: Arc<AtomicBool>,
    wifi_skip_flag: Arc<AtomicBool>,
}

impl WifiConnectTask {
    pub fn new(network_skip_flag: Arc<AtomicBool>, wifi_skip_flag: Arc<AtomicBool>) -> Self {
        Self {
            id: "wifi_connect".to_string(),
            name: "WiFi连接".to_string(),
            network_skip_flag,
            wifi_skip_flag,
        }
    }

    fn execute_internal(&self, context: &TaskExecutionContext) -> Result<()> {
        if self.wifi_skip_flag.load(Ordering::Relaxed) {
            context.log_info("网络已连通，跳过WiFi连接");
            return Err(ActiveKmsError::Skipped("网络已连通".to_string()));
        }

        let manager = WifiManager::new()
            .map_err(|e| ActiveKmsError::Other(format!("无法初始化网络管理器: {}", e)))?;

        let configs = manager.configs();
        if configs.is_empty() || configs.is_default() {
            context.log_error("WiFi未配置，跳过WiFi连接");
            return Err(ActiveKmsError::Skipped("WiFi未配置".to_string()));
        }

        let network_type = manager.get_network_type();
        let config_slice = configs.as_slice();

        if self.network_skip_flag.load(Ordering::Relaxed) {
            context.log_info("网络未连接，直接尝试WiFi连接...");
            return self.connect_wifi(&manager, config_slice, context);
        }

        if network_type == NetworkType::Wireless {
            context.log_info("检测到无线网络，检查当前连接...");
            
            if let Ok(Some(current_ssid)) = manager.get_current_wifi() {
                if config_slice.iter().any(|c| c.ssid == current_ssid) {
                    context.log_info(format!("当前已连接配置的WiFi: {}", current_ssid));
                    return Ok(());
                }
                
                context.log_info(format!("当前WiFi '{}' 不在配置列表中，尝试切换...", current_ssid));
                
                if let Err(e) = manager.disconnect() {
                    context.log_error(format!("断开连接失败: {}", e));
                }
                thread::sleep(Duration::from_secs(1));
            }
        }

        self.connect_wifi(&manager, config_slice, context)
    }

    fn connect_wifi(&self, manager: &WifiManager, configs: Vec<&crate::windows_server::wlan::WifiConfig>, context: &TaskExecutionContext) -> Result<()> {
        let ssids: Vec<&str> = configs.iter().map(|c| c.ssid.as_str()).collect();
        context.log_info(format!("配置的WiFi: {}", ssids.join(", ")));

        if let Some(sender) = context.event_sender() {
            match manager.connect_best_signal(sender, &configs) {
                Ok(connected_ssid) => {
                    context.log_success(format!("已连接到WiFi: {}", connected_ssid));
                    
                    thread::sleep(Duration::from_secs(2));
                    for check_attempt in 0..3 {
                        if check_attempt > 0 {
                            thread::sleep(Duration::from_secs(2));
                        }
                        
                        if manager.is_network_available() {
                            context.log_success("网络连通");
                            return Ok(());
                        }
                    }
                    
                    context.log_error("WiFi已连接但网络暂时不通");
                    Ok(())
                }
                Err(e) => {
                    context.log_error(format!("信号优先连接失败: {}", e));
                    
                    for (idx, config) in configs.iter().enumerate() {
                        context.log_info(format!("尝试连接 {} ({}/{})...", config.ssid, idx + 1, configs.len()));
                        thread::sleep(Duration::from_secs(1));

                        match manager.connect_smart_with_retry(sender, config, 0) {
                            Ok(_) => {
                                context.log_success(format!("已连接到 {}", config.ssid));
                                
                                thread::sleep(Duration::from_secs(2));
                                for check_attempt in 0..3 {
                                    if check_attempt > 0 {
                                        thread::sleep(Duration::from_secs(2));
                                    }
                                    
                                    if manager.is_network_available() {
                                        context.log_success("网络连通");
                                        return Ok(());
                                    }
                                }
                                
                                context.log_error(format!("{} 已连接但网络不通", config.ssid));
                                if let Err(e) = manager.disconnect() {
                                    context.log_error(format!("断开连接失败: {}", e));
                                }
                                thread::sleep(Duration::from_secs(1));
                            }
                            Err(e) => {
                                context.log_error(format!("连接 {} 失败: {}", config.ssid, e));
                            }
                        }
                    }

                    context.log_error("所有WiFi连接尝试失败，继续执行后续任务");
                    Ok(())
                }
            }
        } else {
            Err(ActiveKmsError::Other("Event sender not available".to_string()))
        }
    }
}

#[async_trait]
impl BusinessTask for WifiConnectTask {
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
        vec!["network_check".to_string()]
    }

    async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
        self.execute_internal(context)
    }
    
    fn to_task(&self) -> Task {
        Task::new(self.id().clone(), self.name())
            .with_priority(self.priority())
            .with_dependencies(self.dependencies())
            .with_timeout(Duration::from_secs(40))
    }
}
