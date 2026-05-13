use std::ptr;
use windows::core::PWSTR;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, EDataFlow, IMMDevice, IMMDeviceCollection,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::System::Com::STGM;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::core::GUID;
use windows::Win32::System::Variant::VT_UI4;

use super::{AudioHandle, AudioError};
use crate::error::Result;

const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

const PKEY_AUDIOENDPOINT_FORMFACTOR: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
    pid: 0,
};

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EndpointFormFactor(pub i32);

#[allow(non_upper_case_globals)]
impl EndpointFormFactor {
    pub const RemoteNetworkDevice: EndpointFormFactor = EndpointFormFactor(0);
    pub const Speakers: EndpointFormFactor = EndpointFormFactor(1);
    pub const LineLevel: EndpointFormFactor = EndpointFormFactor(2);
    pub const Headphones: EndpointFormFactor = EndpointFormFactor(3);
    pub const Microphone: EndpointFormFactor = EndpointFormFactor(4);
    pub const Headset: EndpointFormFactor = EndpointFormFactor(5);
    pub const Handset: EndpointFormFactor = EndpointFormFactor(6);
    pub const UnknownDigitalPassthrough: EndpointFormFactor = EndpointFormFactor(7);
    pub const SPDIF: EndpointFormFactor = EndpointFormFactor(8);
    pub const DigitalAudioDisplayDevice: EndpointFormFactor = EndpointFormFactor(9);
    pub const UnknownFormFactor: EndpointFormFactor = EndpointFormFactor(10);
}

impl From<u32> for EndpointFormFactor {
    fn from(value: u32) -> Self {
        EndpointFormFactor(value as i32)
    }
}

impl From<i32> for EndpointFormFactor {
    fn from(value: i32) -> Self {
        EndpointFormFactor(value)
    }
}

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

#[derive(Debug, Clone, PartialEq)]
pub enum AudioDeviceState {
    Active,
    Disabled,
    NotPresent,
    Unplugged,
    Unknown(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AudioDeviceType {
    OnboardSoundCard,
    GraphicsCardAudio,
    MonitorAudio,
    UsbAudio,
    BluetoothAudio,
    VirtualAudio,
    Unknown,
}

impl From<DEVICE_STATE> for AudioDeviceState {
    fn from(state: DEVICE_STATE) -> Self {
        match state.0 {
            0x00000001 => AudioDeviceState::Active,
            0x00000002 => AudioDeviceState::Disabled,
            0x00000004 => AudioDeviceState::NotPresent,
            0x00000008 => AudioDeviceState::Unplugged,
            _ => AudioDeviceState::Unknown(state.0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub state: AudioDeviceState,
    pub device_type: AudioDeviceType,
    pub instance_id: Option<String>,
    pub driver: Option<String>,
}

pub fn enumerate_audio_devices(handle: &AudioHandle) -> Result<Vec<AudioDeviceInfo>> {
    log_info!("开始枚举音频设备");
    
    unsafe {
        let collection = handle.enumerator().EnumAudioEndpoints(
            EDataFlow(0), // eRender
            DEVICE_STATE(0x00000001 | 0x00000002), // DEVICE_STATE_ACTIVE | DEVICE_STATE_DISABLED
        ).map_err(|e| {
            let err_msg = format!("枚举音频设备失败: {}", e);
            log_error!("{}", err_msg);
            AudioError::EnumerationFailed(err_msg)
        })?;
        
        let count = collection.GetCount().map_err(|e| {
            let err_msg = format!("获取设备数量失败: {}", e);
            log_error!("{}", err_msg);
            AudioError::EnumerationFailed(err_msg)
        })?;
        
        log_info!("找到 {} 个音频设备", count);
        
        let mut devices = Vec::with_capacity(count as usize);
        
        for i in 0..count {
            match collection.Item(i) {
                Ok(device) => {
                    if let Ok(info) = get_device_info(&device) {
                        log_info!("设备 {}: {} ({:?})", i + 1, info.name, info.device_type);
                        devices.push(info);
                    }
                }
                Err(_e) => {
                    log_warning!("获取设备 {} 信息失败", i);
                }
            }
        }
        
        log_success!("成功枚举 {} 个音频设备", devices.len());
        Ok(devices)
    }
}

pub fn set_default_audio_device(_handle: &AudioHandle, device_id: &str) -> Result<()> {
    log_info!("设置默认音频设备: {}", device_id);
    
    use com_policy_config::IPolicyConfig;
    use windows::core::Interface;
    use windows::Win32::Media::Audio::eConsole;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    
    unsafe {
        let policy_config: IPolicyConfig = CoCreateInstance(
            &com_policy_config::PolicyConfigClient,
            None,
            CLSCTX_ALL,
        )
        .map_err(|e| AudioError::new(0, format!("创建 IPolicyConfig 失败: {}", e)))?;
        
        let device_id_hstring = windows::core::HSTRING::from(device_id);
        
        policy_config.SetDefaultEndpoint(&device_id_hstring, eConsole)
            .map_err(|e| AudioError::new(0, format!("设置默认设备失败: {}", e)))?;
        
        log_success!("成功设置默认音频设备");
    }
    
    Ok(())
}

pub fn set_default_audio_device_by_type(handle: &AudioHandle, device_type: AudioDeviceType) -> Result<String> {
    log_info!("查找 {:?} 类型的设备并设置为默认", device_type);
    
    let devices = enumerate_audio_devices(handle)?;
    
    let target_device = devices.iter()
        .find(|d| d.device_type == device_type && d.state == AudioDeviceState::Active);
    
    if let Some(device) = target_device {
        log_info!("找到目标设备: {}", device.name);
        log_info!("设备ID: {}", device.id);
        set_default_audio_device(handle, &device.id)?;
        Ok(device.name.clone())
    } else {
        let err_msg = format!("未找到 {:?} 类型的活跃设备", device_type);
        log_warning!("{}", err_msg);
        Err(AudioError::new(0, err_msg).into())
    }
}

fn get_device_info(device: &IMMDevice) -> Result<AudioDeviceInfo> {
    unsafe {
        let id_pwstr = device.GetId().map_err(|e| {
            AudioError::EnumerationFailed(format!("获取设备ID失败: {}", e))
        })?;
        
        let id = id_pwstr.to_string().unwrap_or_else(|_| "未知ID".to_string());
        
        let mut state = AudioDeviceState::Active;
        if let Ok(state_result) = device.GetState() {
            state = AudioDeviceState::from(state_result);
        }
        
        let (name, form_factor, instance_id, driver) = get_device_properties(device);
        
        let device_type = identify_device_type(&name, form_factor, &instance_id, &driver);
        
        let description = name.clone();
        
        Ok(AudioDeviceInfo {
            id,
            name,
            description,
            state,
            device_type,
            instance_id,
            driver,
        })
    }
}

unsafe fn get_device_properties(device: &IMMDevice) -> (String, Option<EndpointFormFactor>, Option<String>, Option<String>) {
    let property_store = match device.OpenPropertyStore(STGM(0)) {
        Ok(store) => store,
        Err(_) => return ("未知设备".to_string(), None, None, None),
    };
    
    let name = match property_store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME) {
        Ok(prop_variant) => {
            if prop_variant.vt() == windows::Win32::System::Variant::VT_LPWSTR {
                prop_variant.to_string()
            } else {
                "未知设备".to_string()
            }
        }
        Err(_) => "未知设备".to_string(),
    };
    
    let form_factor = match property_store.GetValue(&PKEY_AUDIOENDPOINT_FORMFACTOR) {
        Ok(prop_variant) => {
            if prop_variant.vt() == VT_UI4 {
                let value = prop_variant.Anonymous.Anonymous.Anonymous.ulVal;
                Some(EndpointFormFactor::from(value))
            } else {
                None
            }
        }
        Err(_) => None,
    };
    
    (name, form_factor, None, None)
}

fn identify_device_type(name: &str, form_factor: Option<EndpointFormFactor>, instance_id: &Option<String>, _driver: &Option<String>) -> AudioDeviceType {
    if let Some(ff) = form_factor {
        match ff {
            EndpointFormFactor::DigitalAudioDisplayDevice => return AudioDeviceType::MonitorAudio,
            EndpointFormFactor::SPDIF => return AudioDeviceType::MonitorAudio,
            EndpointFormFactor::Headphones => return AudioDeviceType::UsbAudio,
            EndpointFormFactor::Headset => return AudioDeviceType::UsbAudio,
            EndpointFormFactor::Handset => return AudioDeviceType::UsbAudio,
            EndpointFormFactor::RemoteNetworkDevice => return AudioDeviceType::VirtualAudio,
            _ => {}
        }
    }
    
    let name_lower = name.to_lowercase();
    
    if let Some(instance) = instance_id {
        let instance_lower = instance.to_lowercase();
        
        if instance_lower.contains("display") || instance_lower.contains("monitor") {
            return AudioDeviceType::MonitorAudio;
        }
        
        if instance_lower.contains("nvidia") || instance_lower.contains("amd") || 
           instance_lower.contains("radeon") || instance_lower.contains("geforce") ||
           instance_lower.contains("intel&dev_") {
            return AudioDeviceType::GraphicsCardAudio;
        }
        
        if instance_lower.contains("usb") || instance_lower.contains("vid_") {
            return AudioDeviceType::UsbAudio;
        }
        
        if instance_lower.contains("bth") || instance_lower.contains("bluetooth") {
            return AudioDeviceType::BluetoothAudio;
        }
    }
    
    if name_lower.contains("显示器") || name_lower.contains("monitor") || 
       name_lower.contains("hdmi") || name_lower.contains("displayport") ||
       name_lower.contains("dp ") || name_lower.starts_with("dp ") {
        return AudioDeviceType::MonitorAudio;
    }
    
    if name_lower.contains("nvidia") || name_lower.contains("geforce") ||
       name_lower.contains("radeon") || name_lower.contains("显卡") ||
       name_lower.contains("graphics") || name_lower.contains("gpu") ||
       name_lower.contains("intel display audio") ||
       name_lower.contains("hd audio driver for display") ||
       name_lower.contains("amd high definition audio") ||
       name_lower.contains("nvidia high definition audio") ||
       name_lower.contains("nvidia virtual audio") ||
       name_lower.contains("nvidia hdmi") {
        return AudioDeviceType::GraphicsCardAudio;
    }
    
    if name_lower.contains("usb") || name_lower.contains("usbaudio") {
        return AudioDeviceType::UsbAudio;
    }
    
    if name_lower.contains("蓝牙") || name_lower.contains("bluetooth") {
        return AudioDeviceType::BluetoothAudio;
    }
    
    if name_lower.contains("virtual") || name_lower.contains("虚拟") ||
       name_lower.contains("voicemeeter") || name_lower.contains("vb-audio") ||
       name_lower.contains("virtual cable") {
        return AudioDeviceType::VirtualAudio;
    }
    
    if name_lower.contains("realtek") || name_lower.contains("conexant") || 
       name_lower.contains("via ") || name_lower.contains("sigmatel") ||
       name_lower.contains("idt") || name_lower.contains("creative") ||
       name_lower.contains("sound blaster") || name_lower.contains("声卡") ||
       name_lower.contains("high definition audio") && !name_lower.contains("nvidia") && !name_lower.contains("amd") && !name_lower.contains("intel display") {
        return AudioDeviceType::OnboardSoundCard;
    }
    
    AudioDeviceType::Unknown
}
