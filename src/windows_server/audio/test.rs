use std::sync::mpsc::Sender;
use std::time::Duration;

use windows::Win32::Media::Audio::IMMDevice;
use windows::core::{PWSTR, HSTRING};

use super::{AudioHandle, AudioError, playback::AudioPlayback, AudioDeviceType, AudioDeviceState};
use crate::error::Result;
use crate::console::AppEvent;
use crate::console::LogHelper;

macro_rules! log_info {
    ($($arg:tt)*) => {};
}

macro_rules! log_success {
    ($($arg:tt)*) => {};
}

macro_rules! log_warning {
    ($($arg:tt)*) => {};
}

macro_rules! log_error {
    ($($arg:tt)*) => {};
}

#[derive(Debug, Clone)]
pub struct ChannelTestConfig {
    pub device_id: Option<String>,
    pub start_frequency: f32,
    pub end_frequency: f32,
    pub duration_ms: u32,
    pub test_left: bool,
    pub test_right: bool,
    pub volume: f32,
}

impl Default for ChannelTestConfig {
    fn default() -> Self {
        Self {
            device_id: None,
            start_frequency: 20.0,
            end_frequency: 20000.0,
            duration_ms: 5000,
            test_left: true,
            test_right: true,
            volume: 1.0,
        }
    }
}
#[derive(Debug, Clone)]
pub struct AudioChannelTestResult {
    pub device_id: String,
    pub device_name: String,
    pub left_channel_working: bool,
    pub right_channel_working: bool,
    pub errors: Vec<String>,
}

impl AudioChannelTestResult {
    pub fn new(device_id: String, device_name: String) -> Self {
        Self {
            device_id,
            device_name,
            left_channel_working: false,
            right_channel_working: false,
            errors: Vec::new(),
        }
    }

    pub fn summary(&self) -> String {
        let error_str = if self.errors.is_empty() {
            "无".to_string()
        } else {
            self.errors.join(", ")
        };
        
        format!(
            "设备: {}\n左声道: {}\n右声道: {}\n错误: {}",
            self.device_name,
            if self.left_channel_working { "正常" } else { "故障" },
            if self.right_channel_working { "正常" } else { "故障" },
            error_str
        )
    }
}

pub fn test_audio_channels(handle: &AudioHandle, config: ChannelTestConfig) -> Result<AudioChannelTestResult> {
    log_info!("开始音频声道测试");
    
    let devices = super::device::enumerate_audio_devices(handle)?;
    
    if devices.is_empty() {
        log_error!("没有找到音频设备");
        return Err(AudioError::NoAudioDevices.into());
    }

    let target_device = if let Some(device_id) = &config.device_id {
        devices.iter().find(|d| d.id == *device_id)
            .ok_or_else(|| {
                let err_msg = format!("未找到设备ID: {}", device_id);
                log_error!("{}", err_msg);
                AudioError::new(0, err_msg)
            })?
    } else {
        &devices[0]
    };

    log_info!("测试设备: {}", target_device.name);
    log_info!("测试频率范围: {} Hz - {} Hz", config.start_frequency, config.end_frequency);
    log_info!("测试时长: {} ms", config.duration_ms);

    let mut result = AudioChannelTestResult::new(
        target_device.id.clone(),
        target_device.name.clone(),
    );

    let device = get_device_by_id(handle, &target_device.id)?;
    let playback = AudioPlayback::new(&device)?;

    if config.test_left {
        log_info!("测试左声道...");
        match playback.play_frequency_sweep(config.start_frequency, config.end_frequency, config.duration_ms, 0b01, config.volume) {
            Ok(_) => {
                result.left_channel_working = true;
                log_success!("左声道测试成功");
            }
            Err(e) => {
                let err_msg = format!("左声道测试失败: {}", e);
                result.errors.push(err_msg.clone());
                log_error!("{}", err_msg);
            }
        }
        
        std::thread::sleep(Duration::from_millis(500));
    }

    if config.test_right {
        log_info!("测试右声道...");
        match playback.play_frequency_sweep(config.start_frequency, config.end_frequency, config.duration_ms, 0b10, config.volume) {
            Ok(_) => {
                result.right_channel_working = true;
                log_success!("右声道测试成功");
            }
            Err(e) => {
                let err_msg = format!("右声道测试失败: {}", e);
                result.errors.push(err_msg.clone());
                log_error!("{}", err_msg);
            }
        }
    }

    if result.left_channel_working && result.right_channel_working {
        log_success!("声道测试完成，所有声道正常");
    } else {
        log_warning!("声道测试完成，存在故障");
    }

    Ok(result)
}

pub fn test_all_audio_devices(handle: &AudioHandle, config: ChannelTestConfig, sender: &Sender<AppEvent>) -> Result<Vec<AudioChannelTestResult>> {
    log_info!("开始测试所有音频设备");
    
    let devices = super::device::enumerate_audio_devices(handle)?;
    
    if devices.is_empty() {
        log_error!("没有找到音频设备");
        return Err(AudioError::NoAudioDevices.into());
    }
    
    LogHelper::info(sender, format!("发现 {} 个音频设备", devices.len()));
    
    let mut sorted_devices: Vec<_> = devices.into_iter().collect();
    sorted_devices.sort_by(|a, b| {
        let a_priority = match a.device_type {
            AudioDeviceType::OnboardSoundCard => 0,
            AudioDeviceType::GraphicsCardAudio => 1,
            AudioDeviceType::UsbAudio => 2,
            AudioDeviceType::BluetoothAudio => 3,
            AudioDeviceType::MonitorAudio => 4,
            AudioDeviceType::VirtualAudio => 5,
            AudioDeviceType::Unknown => 6,
        };
        let b_priority = match b.device_type {
            AudioDeviceType::OnboardSoundCard => 0,
            AudioDeviceType::GraphicsCardAudio => 1,
            AudioDeviceType::UsbAudio => 2,
            AudioDeviceType::BluetoothAudio => 3,
            AudioDeviceType::MonitorAudio => 4,
            AudioDeviceType::VirtualAudio => 5,
            AudioDeviceType::Unknown => 6,
        };
        a_priority.cmp(&b_priority)
    });
    
    let mut results = Vec::new();
    
    for (idx, device) in sorted_devices.iter().enumerate() {
        LogHelper::info(sender, format!("正在测试播放设备: {}", device.name));
        
        if device.state != AudioDeviceState::Active {
            LogHelper::warning(sender, format!("设备 '{}' 未激活，跳过测试", device.name));
            continue;
        }
        
        let mut test_config = config.clone();
        test_config.device_id = Some(device.id.clone());
        
        match test_audio_channels(handle, test_config) {
            Ok(result) => {
                results.push(result);
            }
            Err(_e) => {
                log_error!("设备测试失败");
            }
        }
        
        if idx < sorted_devices.len() - 1 {
            log_info!("等待 1 秒后继续下一个设备测试");
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    
    log_success!("所有设备测试完成，共测试 {} 个设备", results.len());
    
    Ok(results)
}

fn get_device_by_id(handle: &AudioHandle, device_id: &str) -> Result<IMMDevice> {
    unsafe {
        let id_hstring = HSTRING::from(device_id);
        handle.enumerator().GetDevice(&id_hstring)
            .map_err(|e| AudioError::new(0, format!("获取设备失败: {}", e)).into())
    }
}
