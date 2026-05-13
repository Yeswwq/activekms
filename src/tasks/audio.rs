use crate::{ActiveKmsError, Result};
use crate::scheduler::task::{TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use crate::tasks::BusinessTask;
use crate::windows_server::audio::{AudioHandle, AudioDeviceType, set_default_audio_device_by_type, test_all_audio_devices, ChannelTestConfig};
use crate::utils::winapi::ProcessLauncher;
use async_trait::async_trait;

pub struct AudioTask {
    id: TaskId,
    name: String,
}

impl AudioTask {
    pub fn new() -> Self {
        Self {
            id: "audio_test".to_string(),
            name: "音频测试".to_string(),
        }
    }

    async fn test_audio_devices(&self, context: &TaskExecutionContext) -> Result<()> {
        #[cfg(windows)]
        {
            context.log_info("正在打开声音设置...");
            if let Err(e) = ProcessLauncher::open_sound_settings() {
                context.log_error(format!("打开声音设置失败: {}", e));
            }
            
            context.log_info("正在初始化音频系统...");
            let handle = AudioHandle::new()
                .map_err(|e| {
                    context.log_error(format!("音频系统初始化失败: {}", e));
                    ActiveKmsError::Other(format!("音频系统初始化失败: {}", e))
                })?;
            
            context.log_info("正在设置默认音频设备...");
            let _ = set_default_audio_device_by_type(&handle, AudioDeviceType::OnboardSoundCard)
                .or_else(|_| set_default_audio_device_by_type(&handle, AudioDeviceType::UsbAudio));
            
            context.log_info("正在测试音频设备...");
            
            let config = ChannelTestConfig::default();
            
            if let Some(sender) = context.event_sender() {
                let results = test_all_audio_devices(&handle, config, sender)
                    .map_err(|e| {
                        context.log_error(format!("音频设备测试失败: {}", e));
                        ActiveKmsError::Other(format!("音频设备测试失败: {}", e))
                    })?;
                
                let success_count = results.iter()
                    .filter(|r| r.left_channel_working && r.right_channel_working)
                    .count();
                
                if success_count < results.len() {
                    context.log_error(format!(
                        "音频设备测试: {}/{} 设备正常",
                        success_count,
                        results.len()
                    ));
                } else {
                    context.log_success(format!("所有 {} 个音频设备测试通过", results.len()));
                }
            }
        }
        
        Ok(())
    }
}

impl Default for AudioTask {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl BusinessTask for AudioTask {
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
        vec!["device_cleanup".to_string()]
    }

    async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
        self.test_audio_devices(context).await
    }
}
