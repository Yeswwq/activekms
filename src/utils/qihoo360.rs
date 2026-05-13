#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::System::Registry::{
    RegOpenKeyExW, RegCloseKey, RegQueryValueExW, RegSetValueExW,
    HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, KEY_WOW64_32KEY, REG_SZ, REG_VALUE_TYPE, REG_BINARY
};

const REGISTRY_PATH: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const REGISTRY_VALUE_NAME: &str = "360Safetray";
const STARTUP_APPROVED_PATH: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32";

#[derive(Debug, Clone)]
pub struct Qihoo360Status {
    pub installed: bool,
    pub startup_enabled: bool,
    pub startup_path: Option<String>,
}

impl Default for Qihoo360Status {
    fn default() -> Self {
        Self {
            installed: false,
            startup_enabled: false,
            startup_path: None,
        }
    }
}

pub fn check_360_status() -> Qihoo360Status {
    #[cfg(windows)]
    {
        unsafe {
            let subkey_wide: Vec<u16> = format!("{}\0", REGISTRY_PATH).encode_utf16().collect();
            let value_name_wide: Vec<u16> = format!("{}\0", REGISTRY_VALUE_NAME).encode_utf16().collect();

            let mut hkey = windows::Win32::System::Registry::HKEY::default();

            let result = RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(subkey_wide.as_ptr()),
                None,
                KEY_READ | KEY_WOW64_32KEY,
                &mut hkey,
            );

            if result.0 != 0 {
                return Qihoo360Status::default();
            }

            let mut buffer_size: u32 = 0;
            let mut data_type: REG_VALUE_TYPE = REG_VALUE_TYPE(0);

            let result = RegQueryValueExW(
                hkey,
                PCWSTR(value_name_wide.as_ptr()),
                None,
                Some(&mut data_type),
                None,
                Some(&mut buffer_size),
            );

            if result.0 != 0 {
                let _ = RegCloseKey(hkey);
                return Qihoo360Status::default();
            }

            if data_type != REG_SZ {
                let _ = RegCloseKey(hkey);
                return Qihoo360Status::default();
            }

            let mut buffer: Vec<u16> = vec![0u16; (buffer_size / 2) as usize + 1];
            let result = RegQueryValueExW(
                hkey,
                PCWSTR(value_name_wide.as_ptr()),
                None,
                None,
                Some(buffer.as_mut_ptr() as *mut u8),
                Some(&mut buffer_size),
            );

            let _ = RegCloseKey(hkey);

            if result.0 != 0 {
                return Qihoo360Status::default();
            }

            let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
            let startup_path = String::from_utf16_lossy(&buffer[..len]);
            
            let startup_enabled = check_startup_approved_status();

            Qihoo360Status {
                installed: true,
                startup_enabled,
                startup_path: Some(startup_path),
            }
        }
    }

    #[cfg(not(windows))]
    {
        Qihoo360Status::default()
    }
}

#[cfg(windows)]
fn check_startup_approved_status() -> bool {
    unsafe {
        let approved_path_wide: Vec<u16> = format!("{}\0", STARTUP_APPROVED_PATH).encode_utf16().collect();
        let value_name_wide: Vec<u16> = format!("{}\0", REGISTRY_VALUE_NAME).encode_utf16().collect();
        
        let mut hkey_approved = windows::Win32::System::Registry::HKEY::default();
        
        let result = RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(approved_path_wide.as_ptr()),
            None,
            KEY_READ,
            &mut hkey_approved,
        );
        
        if result.0 != 0 {
            return true;
        }
        
        let mut buffer_size: u32 = 0;
        let mut data_type: REG_VALUE_TYPE = REG_VALUE_TYPE(0);
        
        let result = RegQueryValueExW(
            hkey_approved,
            PCWSTR(value_name_wide.as_ptr()),
            None,
            Some(&mut data_type),
            None,
            Some(&mut buffer_size),
        );
        
        if result.0 != 0 {
            let _ = RegCloseKey(hkey_approved);
            return true;
        }
        
        let mut buffer: Vec<u8> = vec![0u8; buffer_size as usize];
        let result = RegQueryValueExW(
            hkey_approved,
            PCWSTR(value_name_wide.as_ptr()),
            None,
            None,
            Some(buffer.as_mut_ptr()),
            Some(&mut buffer_size),
        );
        
        let _ = RegCloseKey(hkey_approved);
        
        if result.0 != 0 {
            return true;
        }
        
        if buffer.is_empty() {
            return true;
        }
        
        buffer[0] == 0x02
    }
}

pub fn enable_360_startup() -> bool {
    #[cfg(windows)]
    {
        unsafe {
            let approved_path_wide: Vec<u16> = format!("{}\0", STARTUP_APPROVED_PATH).encode_utf16().collect();
            let value_name_wide: Vec<u16> = format!("{}\0", REGISTRY_VALUE_NAME).encode_utf16().collect();
            
            let mut hkey_approved = windows::Win32::System::Registry::HKEY::default();
            
            let result = RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(approved_path_wide.as_ptr()),
                None,
                KEY_WRITE,
                &mut hkey_approved,
            );
            
            if result.0 != 0 {
                return false;
            }
            
            let enabled_value: [u8; 12] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
            
            let result = RegSetValueExW(
                hkey_approved,
                PCWSTR(value_name_wide.as_ptr()),
                None,
                REG_BINARY,
                Some(&enabled_value),
            );
            
            let _ = RegCloseKey(hkey_approved);
            
            result.0 == 0
        }
    }

    #[cfg(not(windows))]
    {
        false
    }
}

pub fn ensure_360_startup_enabled() -> Qihoo360Status {
    let status = check_360_status();
    
    if status.installed && !status.startup_enabled {
        enable_360_startup();
        check_360_status()
    } else {
        status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_paths() {
        println!("========== 注册表路径检查 ==========");
        println!("启动项注册表路径: {}", REGISTRY_PATH);
        println!("启动项值名称: {}", REGISTRY_VALUE_NAME);
        println!("启动批准路径: {}", STARTUP_APPROVED_PATH);
        println!();
    }

    #[cfg(windows)]
    #[test]
    fn test_check_run_registry_key() {
        println!("========== 检查 Run 注册表键 ==========");
        
        unsafe {
            let subkey_wide: Vec<u16> = format!("{}\0", REGISTRY_PATH).encode_utf16().collect();
            let mut hkey = windows::Win32::System::Registry::HKEY::default();
            
            let result = RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(subkey_wide.as_ptr()),
                None,
                KEY_READ | KEY_WOW64_32KEY,
                &mut hkey,
            );
            
            if result.0 == 0 {
                println!("[OK] 成功打开注册表键: {}", REGISTRY_PATH);
                let _ = RegCloseKey(hkey);
            } else {
                println!("[ERROR] 无法打开注册表键: {} (错误码: 0x{:08X})", REGISTRY_PATH, result.0);
                println!("  可能原因: 权限不足或键不存在");
            }
        }
        println!();
    }

    #[cfg(windows)]
    #[test]
    fn test_check_startup_approved_key() {
        println!("========== 检查 StartupApproved 注册表键 ==========");
        
        unsafe {
            let approved_path_wide: Vec<u16> = format!("{}\0", STARTUP_APPROVED_PATH).encode_utf16().collect();
            let mut hkey_approved = windows::Win32::System::Registry::HKEY::default();
            
            let result = RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(approved_path_wide.as_ptr()),
                None,
                KEY_READ,
                &mut hkey_approved,
            );
            
            if result.0 == 0 {
                println!("[OK] 成功打开注册表键: {}", STARTUP_APPROVED_PATH);
                let _ = RegCloseKey(hkey_approved);
            } else {
                println!("[ERROR] 无法打开注册表键: {} (错误码: 0x{:08X})", STARTUP_APPROVED_PATH, result.0);
                println!("  可能原因: 权限不足或键不存在");
            }
        }
        println!();
    }

    #[cfg(windows)]
    #[test]
    fn test_360_startup_value_exists() {
        println!("========== 检查 360 启动项值 ==========");
        
        unsafe {
            let subkey_wide: Vec<u16> = format!("{}\0", REGISTRY_PATH).encode_utf16().collect();
            let value_name_wide: Vec<u16> = format!("{}\0", REGISTRY_VALUE_NAME).encode_utf16().collect();
            let mut hkey = windows::Win32::System::Registry::HKEY::default();
            
            let result = RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(subkey_wide.as_ptr()),
                None,
                KEY_READ | KEY_WOW64_32KEY,
                &mut hkey,
            );
            
            if result.0 != 0 {
                println!("[ERROR] 无法打开注册表键 (错误码: 0x{:08X})", result.0);
                return;
            }
            
            let mut buffer_size: u32 = 0;
            let mut data_type: REG_VALUE_TYPE = REG_VALUE_TYPE(0);
            
            let result = RegQueryValueExW(
                hkey,
                PCWSTR(value_name_wide.as_ptr()),
                None,
                Some(&mut data_type),
                None,
                Some(&mut buffer_size),
            );
            
            if result.0 == 0 {
                println!("[OK] 找到 360 启动项值: {}", REGISTRY_VALUE_NAME);
                println!("  数据类型: {:?}", data_type);
                println!("  数据大小: {} 字节", buffer_size);
                
                if data_type == REG_SZ && buffer_size > 0 {
                    let mut buffer: Vec<u16> = vec![0u16; (buffer_size / 2) as usize + 1];
                    let result = RegQueryValueExW(
                        hkey,
                        PCWSTR(value_name_wide.as_ptr()),
                        None,
                        None,
                        Some(buffer.as_mut_ptr() as *mut u8),
                        Some(&mut buffer_size),
                    );
                    
                    if result.0 == 0 {
                        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
                        let value = String::from_utf16_lossy(&buffer[..len]);
                        println!("  启动路径: {}", value);
                    }
                }
            } else {
                println!("[INFO] 未找到 360 启动项值: {} (错误码: 0x{:08X})", REGISTRY_VALUE_NAME, result.0);
                println!("  这可能意味着 360 安全中心未安装或未设置启动项");
            }
            
            let _ = RegCloseKey(hkey);
        }
        println!();
    }

    #[cfg(windows)]
    #[test]
    fn test_360_startup_approved_status() {
        println!("========== 检查 360 启动项启用/禁用状态 ==========");
        
        unsafe {
            let approved_path_wide: Vec<u16> = format!("{}\0", STARTUP_APPROVED_PATH).encode_utf16().collect();
            let value_name_wide: Vec<u16> = format!("{}\0", REGISTRY_VALUE_NAME).encode_utf16().collect();
            let mut hkey_approved = windows::Win32::System::Registry::HKEY::default();
            
            let result = RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(approved_path_wide.as_ptr()),
                None,
                KEY_READ,
                &mut hkey_approved,
            );
            
            if result.0 != 0 {
                println!("[INFO] 无法打开 StartupApproved 键 (错误码: 0x{:08X})", result.0);
                println!("  如果 360 启动项存在，则默认为启用状态");
                println!("  结论: 启动项状态 = 启用");
                return;
            }
            
            let mut buffer_size: u32 = 0;
            let mut data_type: REG_VALUE_TYPE = REG_VALUE_TYPE(0);
            
            let result = RegQueryValueExW(
                hkey_approved,
                PCWSTR(value_name_wide.as_ptr()),
                None,
                Some(&mut data_type),
                None,
                Some(&mut buffer_size),
            );
            
            if result.0 != 0 {
                println!("[INFO] StartupApproved 中无 360 记录 (错误码: 0x{:08X})", result.0);
                println!("  这意味着启动项未被禁用过");
                println!("  结论: 启动项状态 = 启用");
                let _ = RegCloseKey(hkey_approved);
                return;
            }
            
            let mut buffer: Vec<u8> = vec![0u8; buffer_size as usize];
            let result = RegQueryValueExW(
                hkey_approved,
                PCWSTR(value_name_wide.as_ptr()),
                None,
                None,
                Some(buffer.as_mut_ptr()),
                Some(&mut buffer_size),
            );
            
            let _ = RegCloseKey(hkey_approved);
            
            if result.0 != 0 {
                println!("[ERROR] 读取 StartupApproved 值失败 (错误码: 0x{:08X})", result.0);
                return;
            }
            
            println!("[OK] 找到 StartupApproved 记录");
            println!("  数据大小: {} 字节", buffer_size);
            println!("  原始数据: {:02X?}", buffer);
            
            if !buffer.is_empty() {
                let first_byte = buffer[0];
                println!("  首字节值: 0x{:02X}", first_byte);
                
                if first_byte == 0x02 {
                    println!("  解析结果: 启动项状态 = 启用 (0x02)");
                } else if first_byte == 0x03 {
                    println!("  解析结果: 启动项状态 = 禁用 (0x03)");
                } else {
                    println!("  解析结果: 启动项状态 = 未知 (非标准值)");
                }
            } else {
                println!("  数据为空，默认为启用状态");
            }
        }
        println!();
    }

    #[test]
    fn test_check_360_status_full() {
        println!("========== 完整 360 状态检查 ==========");
        
        let status = check_360_status();
        
        println!("检测结果:");
        println!("  已安装: {}", status.installed);
        println!("  启动项启用: {}", status.startup_enabled);
        
        if let Some(path) = &status.startup_path {
            println!("  启动路径: {}", path);
        } else {
            println!("  启动路径: (未设置)");
        }
        
        println!();
        println!("状态结构体: {:?}", status);
        println!();
    }

    #[cfg(windows)]
    #[test]
    fn test_enable_360_startup_dry_run() {
        println!("========== 测试启用 360 启动项 (模拟) ==========");
        
        let status_before = check_360_status();
        println!("操作前状态:");
        println!("  已安装: {}", status_before.installed);
        println!("  启动项启用: {}", status_before.startup_enabled);
        
        if !status_before.installed {
            println!();
            println!("[SKIP] 360 未安装，跳过启用测试");
            return;
        }
        
        if status_before.startup_enabled {
            println!();
            println!("[INFO] 启动项已启用，无需修改");
            return;
        }
        
        println!();
        println!("尝试启用启动项...");
        
        let success = enable_360_startup();
        
        if success {
            println!("[OK] 启用操作成功");
            
            let status_after = check_360_status();
            println!("操作后状态:");
            println!("  启动项启用: {}", status_after.startup_enabled);
        } else {
            println!("[ERROR] 启用操作失败");
            println!("  可能原因: 权限不足");
        }
        println!();
    }

    #[test]
    fn test_ensure_360_startup_enabled_full() {
        println!("========== 确保 360 启动项启用 (完整流程) ==========");
        
        let status = ensure_360_startup_enabled();
        
        println!("最终状态:");
        println!("  已安装: {}", status.installed);
        println!("  启动项启用: {}", status.startup_enabled);
        
        if let Some(path) = &status.startup_path {
            println!("  启动路径: {}", path);
        }
        
        println!();
        
        if status.installed {
            if status.startup_enabled {
                println!("[OK] 360 安全中心启动项已正确启用");
            } else {
                println!("[WARNING] 360 安全中心启动项未能启用");
                println!("  可能需要管理员权限");
            }
        } else {
            println!("[INFO] 未检测到 360 安全中心");
        }
        println!();
    }
}
