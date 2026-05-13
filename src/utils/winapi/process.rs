use crate::error::ActiveKmsError;
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::ShellExecuteW;

pub struct ProcessLauncher;

impl ProcessLauncher {
    pub fn open_msc(msc_name: &str) -> Result<(), ActiveKmsError> {
        let wide_path = Self::to_wide_string(msc_name);
        let operation = Self::to_wide_string("open");
        
        unsafe {
            let result = ShellExecuteW(
                None,
                PCWSTR(operation.as_ptr()),
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
            
            let result_value = result.0 as isize;
            if result_value <= 32 {
                return Err(ActiveKmsError::Other(format!(
                    "无法打开 {}: 错误码 {}",
                    msc_name,
                    result_value
                )));
            }
        }
        
        Ok(())
    }

    pub fn open_cpl(cpl_name: &str) -> Result<(), ActiveKmsError> {
        let wide_path = Self::to_wide_string(cpl_name);
        let operation = Self::to_wide_string("open");
        
        unsafe {
            let result = ShellExecuteW(
                None,
                PCWSTR(operation.as_ptr()),
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
            
            let result_value = result.0 as isize;
            if result_value <= 32 {
                return Err(ActiveKmsError::Other(format!(
                    "无法打开 {}: 错误码 {}",
                    cpl_name,
                    result_value
                )));
            }
        }
        
        Ok(())
    }

    pub fn open_sound_settings() -> Result<(), ActiveKmsError> {
        let wide_path = Self::to_wide_string("ms-settings:sound");
        let operation = Self::to_wide_string("open");
        
        unsafe {
            let result = ShellExecuteW(
                None,
                PCWSTR(operation.as_ptr()),
                PCWSTR(wide_path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
            
            let result_value = result.0 as isize;
            if result_value <= 32 {
                let wide_path = Self::to_wide_string("control");
                let wide_args = Self::to_wide_string("mmsys.cpl");
                
                let result = ShellExecuteW(
                    None,
                    PCWSTR(operation.as_ptr()),
                    PCWSTR(wide_path.as_ptr()),
                    PCWSTR(wide_args.as_ptr()),
                    PCWSTR::null(),
                    windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
                );
                
                let result_value = result.0 as isize;
                if result_value <= 32 {
                    return Err(ActiveKmsError::Other(format!(
                        "无法打开声音设置: 错误码 {}",
                        result_value
                    )));
                }
            }
        }
        
        Ok(())
    }

    pub fn open_sound_control_panel() -> Result<(), ActiveKmsError> {
        let wide_path = Self::to_wide_string("control");
        let operation = Self::to_wide_string("open");
        let wide_args = Self::to_wide_string("mmsys.cpl");
        
        unsafe {
            let result = ShellExecuteW(
                None,
                PCWSTR(operation.as_ptr()),
                PCWSTR(wide_path.as_ptr()),
                PCWSTR(wide_args.as_ptr()),
                PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
            
            let result_value = result.0 as isize;
            if result_value <= 32 {
                return Err(ActiveKmsError::Other(format!(
                    "无法打开声音控制面板: 错误码 {}",
                    result_value
                )));
            }
        }
        
        Ok(())
    }

    pub fn open_url(url: &str) -> Result<(), ActiveKmsError> {
        let wide_url = Self::to_wide_string(url);
        let operation = Self::to_wide_string("open");
        
        unsafe {
            let result = ShellExecuteW(
                None,
                PCWSTR(operation.as_ptr()),
                PCWSTR(wide_url.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
            
            let result_value = result.0 as isize;
            if result_value <= 32 {
                return Err(ActiveKmsError::Other(format!(
                    "无法打开URL {}: 错误码 {}",
                    url,
                    result_value
                )));
            }
        }
        
        Ok(())
    }

    pub fn run_executable(exe_path: &str, args: Option<&str>) -> Result<(), ActiveKmsError> {
        let wide_path = Self::to_wide_string(exe_path);
        let operation = Self::to_wide_string("open");
        let wide_args = args.map(Self::to_wide_string);
        
        let args_ptr = wide_args.as_ref().map_or(PCWSTR::null(), |a| PCWSTR(a.as_ptr()));
        
        unsafe {
            let result = ShellExecuteW(
                None,
                PCWSTR(operation.as_ptr()),
                PCWSTR(wide_path.as_ptr()),
                args_ptr,
                PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
            
            let result_value = result.0 as isize;
            if result_value <= 32 {
                return Err(ActiveKmsError::Other(format!(
                    "无法运行 {}: 错误码 {}",
                    exe_path,
                    result_value
                )));
            }
        }
        
        Ok(())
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
    fn test_open_task_manager() {
        ProcessLauncher::run_executable("taskmgr.exe", None).unwrap();
    }
    
    #[test]
    fn test_open_sound_settings() {
        ProcessLauncher::open_sound_settings().unwrap();
    }
}
