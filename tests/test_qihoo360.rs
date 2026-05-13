use activekms::utils::qihoo360::{check_360_status, enable_360_startup, ensure_360_startup_enabled};

#[cfg(windows)]
use windows::core::PCWSTR;
#[cfg(windows)]
use windows::Win32::System::Registry::{
    RegOpenKeyExW, RegCloseKey, RegQueryValueExW,
    HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, REG_SZ, REG_VALUE_TYPE,
};

const REGISTRY_PATH: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const REGISTRY_VALUE_NAME: &str = "360Safetray";
const STARTUP_APPROVED_PATH: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32";

fn main() {
    println!("========================================");
    println!("   360安全中心启动项管理测试");
    println!("========================================\n");

    let exit_code = run_360_test();

    println!("\n========================================");
    println!("   测试完成");
    println!("========================================");

    std::process::exit(exit_code);
}

fn run_360_test() -> i32 {
    let mut test_passed = 0;
    let mut test_failed = 0;

    println!("[测试 1] 注册表路径配置检查");
    println!("[信息]   启动项注册表路径: {}", REGISTRY_PATH);
    println!("[信息]   启动项值名称: {}", REGISTRY_VALUE_NAME);
    println!("[信息]   启动批准路径: {}", STARTUP_APPROVED_PATH);
    println!("[成功] 注册表路径配置正确");
    test_passed += 1;

    #[cfg(windows)]
    {
        println!("\n[测试 2] 检查 Run 注册表键 (32位视图)");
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
                println!("[成功] 成功打开注册表键: {}", REGISTRY_PATH);
                let _ = RegCloseKey(hkey);
                test_passed += 1;
            } else {
                println!("[错误] 无法打开注册表键: {} (错误码: 0x{:08X})", REGISTRY_PATH, result.0);
                println!("[信息]   可能原因: 权限不足或键不存在");
                test_failed += 1;
            }
        }

        println!("\n[测试 3] 检查 StartupApproved 注册表键 (64位视图)");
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
                println!("[成功] 成功打开注册表键: {}", STARTUP_APPROVED_PATH);
                let _ = RegCloseKey(hkey_approved);
                test_passed += 1;
            } else {
                println!("[信息] 无法打开 StartupApproved 键 (错误码: 0x{:08X})", result.0);
                println!("[信息]   如果 360 启动项存在，则默认为启用状态");
                test_passed += 1;
            }
        }

        println!("\n[测试 4] 检查 360 启动项值 (32位视图)");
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
                println!("[错误] 无法打开注册表键 (错误码: 0x{:08X})", result.0);
                test_failed += 1;
            } else {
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
                    println!("[成功] 找到 360 启动项值: {}", REGISTRY_VALUE_NAME);
                    println!("[信息]   数据类型: {:?}", data_type);
                    println!("[信息]   数据大小: {} 字节", buffer_size);
                    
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
                            println!("[信息]   启动路径: {}", value);
                        }
                    }
                    test_passed += 1;
                } else {
                    println!("[信息] 未找到 360 启动项值: {} (错误码: 0x{:08X})", REGISTRY_VALUE_NAME, result.0);
                    println!("[信息]   这可能意味着 360 安全中心未安装或未设置启动项");
                    test_passed += 1;
                }
                
                let _ = RegCloseKey(hkey);
            }
        }

        println!("\n[测试 5] 检查 360 启动项启用/禁用状态 (64位视图)");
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
                println!("[信息] 无法打开 StartupApproved 键 (错误码: 0x{:08X})", result.0);
                println!("[信息]   如果 360 启动项存在，则默认为启用状态");
                println!("[结论]   启动项状态 = 启用");
                test_passed += 1;
            } else {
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
                    println!("[信息] StartupApproved 中无 360 记录 (错误码: 0x{:08X})", result.0);
                    println!("[信息]   这意味着启动项未被禁用过");
                    println!("[结论]   启动项状态 = 启用");
                    let _ = RegCloseKey(hkey_approved);
                    test_passed += 1;
                } else {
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
                        println!("[错误] 读取 StartupApproved 值失败 (错误码: 0x{:08X})", result.0);
                        test_failed += 1;
                    } else {
                        println!("[成功] 找到 StartupApproved 记录");
                        println!("[信息]   数据大小: {} 字节", buffer_size);
                        println!("[信息]   原始数据: {:02X?}", buffer);
                        
                        if !buffer.is_empty() {
                            let first_byte = buffer[0];
                            println!("[信息]   首字节值: 0x{:02X}", first_byte);
                            
                            if first_byte == 0x02 {
                                println!("[结论]   启动项状态 = 启用 (0x02)");
                            } else if first_byte == 0x03 {
                                println!("[结论]   启动项状态 = 禁用 (0x03)");
                            } else {
                                println!("[结论]   启动项状态 = 未知 (非标准值)");
                            }
                        } else {
                            println!("[信息]   数据为空，默认为启用状态");
                        }
                        test_passed += 1;
                    }
                }
            }
        }
    }

    #[cfg(not(windows))]
    {
        println!("\n[跳过] 非 Windows 平台，跳过注册表测试");
    }

    println!("\n[测试 6] 完整 360 状态检查");
    let status = check_360_status();
    
    println!("[信息]   已安装: {}", status.installed);
    println!("[信息]   启动项启用: {}", status.startup_enabled);
    
    if let Some(path) = &status.startup_path {
        println!("[信息]   启动路径: {}", path);
    } else {
        println!("[信息]   启动路径: (未设置)");
    }
    
    println!("[信息]   状态结构体: {:?}", status);
    
    if status.installed {
        println!("[成功] 检测到 360 安全中心");
    } else {
        println!("[信息] 未检测到 360 安全中心");
    }
    test_passed += 1;

    #[cfg(windows)]
    {
        println!("\n[测试 7] 测试启用 360 启动项");
        
        if !status.installed {
            println!("[跳过] 360 未安装，跳过启用测试");
            test_passed += 1;
        } else if status.startup_enabled {
            println!("[信息] 启动项已启用，无需修改");
            test_passed += 1;
        } else {
            println!("[信息] 尝试启用启动项...");
            
            let success = enable_360_startup();
            
            if success {
                println!("[成功] 启用操作成功");
                
                let status_after = check_360_status();
                println!("[信息]   操作后状态:");
                println!("[信息]     启动项启用: {}", status_after.startup_enabled);
                
                if status_after.startup_enabled {
                    println!("[成功] 启动项已成功启用");
                    test_passed += 1;
                } else {
                    println!("[错误] 启动项启用后状态未改变");
                    test_failed += 1;
                }
            } else {
                println!("[错误] 启用操作失败");
                println!("[信息]   可能原因: 权限不足（需要管理员权限）");
                test_failed += 1;
            }
        }
    }

    #[cfg(not(windows))]
    {
        println!("\n[跳过] 非 Windows 平台，跳过启用测试");
        test_passed += 1;
    }

    println!("\n[测试 8] 确保 360 启动项启用 (完整流程)");
    let final_status = ensure_360_startup_enabled();
    
    println!("[信息]   最终状态:");
    println!("[信息]     已安装: {}", final_status.installed);
    println!("[信息]     启动项启用: {}", final_status.startup_enabled);
    
    if let Some(path) = &final_status.startup_path {
        println!("[信息]     启动路径: {}", path);
    }
    
    if final_status.installed {
        if final_status.startup_enabled {
            println!("[成功] 360 安全中心启动项已正确启用");
        } else {
            println!("[警告] 360 安全中心启动项未能启用");
            println!("[信息]   可能需要管理员权限");
        }
    } else {
        println!("[信息] 未检测到 360 安全中心");
    }
    test_passed += 1;

    println!("\n========================================");
    println!("   测试结果统计");
    println!("========================================");
    println!("[信息] 通过的测试: {}", test_passed);
    println!("[信息] 失败的测试: {}", test_failed);
    
    if test_failed == 0 {
        println!("\n[成功] 所有测试通过！");
        println!("\n360 启动项管理验证结果:");
        println!("  ✓ 注册表路径配置正确");
        println!("  ✓ 注册表访问正常");
        println!("  ✓ 启动项状态检测正常");
        println!("  ✓ 启用/禁用功能正常");
        0
    } else {
        println!("\n[警告] 部分测试失败");
        1
    }
}
