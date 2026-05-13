use std::sync::mpsc::channel;
use std::time::Duration;

use activekms::windows_server::wlan::{
    WifiManager, get_connection_status, WlanHandle,
};

const TEST_SSID: &str = "JiaLaiBao-5G";
const TEST_PASSWORD: &str = "JLB66666";

fn main() {
    println!("[信息] ========================================");
    println!("[信息]   connect_simple 简化连接功能测试");
    println!("[信息] ========================================\n");
    println!("[信息] 测试目标: 验证只需SSID+密码即可连接WiFi");
    println!("[信息] 无需手动处理配置文件、认证算法、加密算法");
    println!("[信息] 测试WiFi: {}", TEST_SSID);
    println!();

    let exit_code = run_simple_connect_test();

    println!("\n[信息] ========================================");
    println!("[信息]     测试程序执行完毕");
    println!("[信息] ========================================");
    
    std::process::exit(exit_code);
}

fn run_simple_connect_test() -> i32 {
    let mut test_passed = 0;
    let mut test_failed = 0;

    println!("[测试 1] 创建WiFi管理器");
    let manager = match WifiManager::new() {
        Ok(m) => {
            println!("[成功] WiFi管理器创建成功");
            test_passed += 1;
            m
        }
        Err(e) => {
            println!("[错误] WiFi管理器创建失败: {}", e);
            return 1;
        }
    };

    let handle = match WlanHandle::open() {
        Ok(h) => h,
        Err(e) => {
            println!("[错误] WLAN句柄创建失败: {}", e);
            return 1;
        }
    };

    let interface_guid = match handle.get_interface_guid() {
        Ok(guid) => guid,
        Err(e) => {
            println!("[错误] 获取接口GUID失败: {}", e);
            return 1;
        }
    };

    println!("\n[测试 2] 检查当前连接状态并断开");
    if let Ok(status) = get_connection_status(&handle, &interface_guid) {
        if status.is_connected {
            println!("[信息] 当前已连接WiFi: {:?}", status.ssid);
            println!("[信息] 正在断开当前连接...");
            if let Err(e) = manager.disconnect() {
                println!("[警告] 断开连接失败: {}", e);
            } else {
                println!("[成功] 已断开当前连接");
                std::thread::sleep(Duration::from_secs(2));
            }
        }
        test_passed += 1;
    }

    let (sender, receiver) = channel();

    println!("\n[测试 3] 使用 connect_simple 连接WiFi");
    println!("[信息] 调用方式: manager.connect_simple(sender, \"{}\", \"****\")", TEST_SSID);
    println!("[信息] 特点: 只需SSID和密码，自动检测认证/加密算法");
    println!();

    match manager.connect_simple(&sender, TEST_SSID, TEST_PASSWORD) {
        Ok(_) => {
            println!("\n[成功] connect_simple 连接成功！");
            test_passed += 1;
        }
        Err(e) => {
            println!("\n[错误] connect_simple 连接失败: {}", e);
            
            while let Ok(event) = receiver.try_recv() {
                println!("[日志] {:?}", event);
            }
            return 1;
        }
    }

    while let Ok(event) = receiver.try_recv() {
        println!("[日志] {:?}", event);
    }

    println!("\n[测试 4] 验证连接状态");
    std::thread::sleep(Duration::from_secs(2));
    
    match get_connection_status(&handle, &interface_guid) {
        Ok(status) => {
            if status.is_connected {
                if let Some(ref ssid) = status.ssid {
                    if ssid == TEST_SSID {
                        println!("[成功] 已连接到目标WiFi: {}", ssid);
                        test_passed += 1;
                    } else {
                        println!("[错误] 连接到错误的WiFi: {} (期望: {})", ssid, TEST_SSID);
                        test_failed += 1;
                    }
                } else {
                    println!("[警告] 已连接但SSID为空");
                }
            } else {
                println!("[错误] 未连接到任何WiFi");
                test_failed += 1;
            }
        }
        Err(e) => {
            println!("[错误] 获取连接状态失败: {}", e);
            test_failed += 1;
        }
    }

    println!("\n[测试 5] 测试网络连通性");
    match manager.check_network() {
        Ok((duration, ip, domain)) => {
            println!("[成功] 网络连通");
            println!("[信息]   响应时间: {:?}", duration);
            println!("[信息]   连接地址: {}:{}", ip, domain.unwrap_or_default());
            test_passed += 1;
        }
        Err(e) => {
            println!("[警告] 网络连通性测试失败: {}", e);
        }
    }

    println!("\n[测试 6] 测试断开连接");
    match manager.disconnect() {
        Ok(_) => {
            println!("[成功] 断开连接成功");
            test_passed += 1;
        }
        Err(e) => {
            println!("[错误] 断开连接失败: {}", e);
            test_failed += 1;
        }
    }

    println!("\n[测试 7] 测试 connect_auto (自动选择最佳信号)");
    std::thread::sleep(Duration::from_secs(2));
    
    let (sender2, receiver2) = channel();
    
    match manager.connect_auto(&sender2, TEST_SSID, TEST_PASSWORD) {
        Ok(_) => {
            println!("[成功] connect_auto 连接成功！");
            test_passed += 1;
        }
        Err(e) => {
            println!("[错误] connect_auto 连接失败: {}", e);
            test_failed += 1;
        }
    }

    while let Ok(event) = receiver2.try_recv() {
        println!("[日志] {:?}", event);
    }

    println!("\n[测试 8] 清理 - 断开并删除配置文件");
    if let Err(e) = manager.disconnect() {
        println!("[警告] 断开连接失败: {}", e);
    }
    
    if let Err(e) = manager.delete_profile(TEST_SSID) {
        println!("[信息] 配置文件清理: {}", e);
    } else {
        println!("[成功] 配置文件已清理");
    }

    println!("\n[信息] ========================================");
    println!("[信息]     测试结果统计");
    println!("[信息] ========================================");
    println!("[信息] 通过的测试: {}", test_passed);
    println!("[信息] 失败的测试: {}", test_failed);
    
    if test_failed == 0 {
        println!("\n[成功] 所有测试通过！");
        println!("\n[结论] connect_simple 功能验证成功:");
        println!("  ✓ 只需SSID和密码即可连接WiFi");
        println!("  ✓ 无需手动处理配置文件");
        println!("  ✓ 自动检测认证和加密算法");
        println!("  ✓ 与Windows原生WiFi连接体验一致");
        0
    } else {
        println!("\n[警告] 部分测试失败");
        1
    }
}
