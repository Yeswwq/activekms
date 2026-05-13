use crate::error::ActiveKmsError;
use windows::core::PCWSTR;
use windows::Win32::System::EventLog::{
    EvtClearLog, EvtNextChannelPath, EvtOpenChannelEnum,
};

pub struct EventLogCleaner;

impl EventLogCleaner {
    pub fn clear_all_logs() -> Result<(usize, usize), ActiveKmsError> {
        let channels = Self::enumerate_channels()?;
        let mut success_count = 0usize;
        let mut fail_count = 0usize;

        for channel in channels {
            match Self::clear_log(&channel) {
                Ok(_) => success_count += 1,
                Err(_) => fail_count += 1,
            }
        }

        Ok((success_count, fail_count))
    }

    pub fn clear_log(channel_path: &str) -> Result<(), ActiveKmsError> {
        let wide_path = Self::to_wide_string(channel_path);

        unsafe {
            let result = EvtClearLog(
                None,
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
                0,
            );

            if let Err(e) = result {
                return Err(ActiveKmsError::Other(format!(
                    "清除日志 {} 失败: {}",
                    channel_path, e
                )));
            }
        }

        Ok(())
    }

    fn enumerate_channels() -> Result<Vec<String>, ActiveKmsError> {
        let mut channels = Vec::new();

        unsafe {
            let enum_handle = EvtOpenChannelEnum(None, 0)
                .map_err(|e| ActiveKmsError::Other(format!("无法打开通道枚举: {}", e)))?;

            let mut buffer: Vec<u16> = vec![0; 1024];
            let mut buffer_used = 0u32;

            loop {
                let result = EvtNextChannelPath(
                    enum_handle,
                    Some(&mut buffer),
                    &mut buffer_used,
                );

                if result.is_err() {
                    let error = windows::Win32::Foundation::GetLastError();
                    if error.0 == 0x103 {
                        break;
                    }
                    if error.0 == 0x7A {
                        buffer.resize(buffer_used as usize, 0);
                        continue;
                    }
                    return Err(ActiveKmsError::Other(format!(
                        "枚举通道失败: 错误码 {}",
                        error.0
                    )));
                }

                let end_pos = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
                if end_pos > 0 {
                    let channel = String::from_utf16_lossy(&buffer[..end_pos]);
                    channels.push(channel);
                }
            }
        }

        Ok(channels)
    }

    fn to_wide_string(s: &str) -> Vec<u16> {
        let mut wide: Vec<u16> = s.encode_utf16().collect();
        wide.push(0);
        wide
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enumerate_channels() {
        let channels = EventLogCleaner::enumerate_channels().unwrap();
        println!("Found {} event log channels", channels.len());
        for channel in channels.iter().take(10) {
            println!("  - {}", channel);
        }
    }
}
