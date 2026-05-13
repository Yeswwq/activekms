use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, CoCreateInstance, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator};

use super::{AudioError};
use crate::error::Result;

pub struct AudioHandle {
    enumerator: IMMDeviceEnumerator,
}

impl AudioHandle {
    pub fn new() -> Result<Self> {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            if hr.is_err() {
                return Err(AudioError::ComInitFailed(format!("COM初始化失败: {:?}", hr)).into());
            }
        }

        let enumerator: IMMDeviceEnumerator = unsafe {
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| AudioError::new(0, format!("创建设备枚举器失败: {}", e)))?
        };

        Ok(Self {
            enumerator,
        })
    }

    pub fn enumerator(&self) -> &IMMDeviceEnumerator {
        &self.enumerator
    }
}

impl Drop for AudioHandle {
    fn drop(&mut self) {
        // 让Rust自动处理enumerator的释放
        // COM将在进程退出时自动清理
    }
}
