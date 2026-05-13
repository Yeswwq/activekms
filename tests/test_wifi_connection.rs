use std::sync::mpsc::channel;
use std::time::Duration;

use activekms::windows_server::wlan::{
    WifiManager, WifiConfig, get_connection_status, scan_networks,
    find_network_by_ssid, WlanHandle,
};

const TEST_SSID: &str = "JiaLaiBao-5G";
const TEST_PASSWORD: &str = "JLB66666";

fn main() {
    println!("[信息] ========================================");
    println!("[信息]     WiFi动态连接功能测试程序");
    println!("[信息] ========================================\n");
    println!("[信息] 测试目标WiFi: {}", TEST_SSID);
    println!("[信息] 测试密码: {}\n", TEST_PASSWORD);

    let exit_code = run_wifi_test();

    println!("\n[信息] ========================================");
    println!("[信息]     测试程序执行完毕");
    println!("[信息] ========================================");
    
    std::process::exit(exit_code);
}

fn run_wifi_test() -> i32 {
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

    println!("\n[测试 2] 扫描WiFi网络");
    let networks = match scan_networks(&handle, &interface_guid) {
        Ok(nets) => {
            println!("[成功] 扫描完成，发现 {} 个WiFi网络", nets.len());
            test_passed += 1;
            nets
        }
        Err(e) => {
            println!("[错误] 扫描失败: {}", e);
            return 1;
        }
    };

    println!("\n[测试 3] 查找目标WiFi");
    match find_network_by_ssid(&networks, TEST_SSID) {
        Some(net) => {
            println!("[成功] 找到目标WiFi: {}", TEST_SSID);
            println!("[信息]   信号强度: {}%", net.signal_quality);
            println!("[信息]   认证算法: {}", net.auth_algorithm_str());
            println!("[信息]   加密算法: {}", net.cipher_algorithm_str());
            println!("[信息]   可连接: {}", net.can_connect());
            test_passed += 1;
        }
        None => {
            println!("[错误] 未找到目标WiFi: {}", TEST_SSID);
            return 1;
        }
    };

    println!("\n[测试 4] 检查当前连接状态");
    match get_connection_status(&handle, &interface_guid) {
        Ok(status) => {
            println!("[成功] 获取连接状态成功");
            println!("[信息]   是否已连接: {}", status.is_connected);
            if let Some(ref ssid) = status.ssid {
                println!("[信息]   当前连接的WiFi: {}", ssid);
            }
            if status.is_connected {
                println!("[信息]   正在断开当前连接...");
                let _ = manager.disconnect();
                std::thread::sleep(Duration::from_secs(2));
            }
            test_passed += 1;
        }
        Err(e) => {
            println!("[错误] 获取连接状态失败: {}", e);
            return 1;
        }
    }

    println!("\n[测试 5] 使用 connect_simple 连接WiFi");
    let (sender, receiver) = channel();
    
    match manager.connect_simple(&sender, TEST_SSID, TEST_PASSWORD) {
        Ok(_) => {
            println!("[成功] connect_simple 连接成功");
            test_passed += 1;
        }
        Err(e) => {
            println!("[错误] connect_simple 连接失败: {}", e);
            test_failed += 1;
        }
    }

    while let Ok(event) = receiver.try_recv() {
        println!("[日志] {:?}", event);
    }

    println!("\n[测试 6] 验证连接状态");
    std::thread::sleep(Duration::from_secs(2));
    
    match get_connection_status(&handle, &interface_guid) {
        Ok(status) => {
            if status.is_connected && status.ssid.as_deref() == Some(TEST_SSID) {
                println!("[成功] 已连接到目标WiFi: {}", TEST_SSID);
                test_passed += 1;
            } else {
                println!("[错误] 未连接到目标WiFi");
                test_failed += 1;
            }
        }
        Err(e) => {
            println!("[错误] 获取连接状态失败: {}", e);
            test_failed += 1;
        }
    }

    println!("\n[测试 7] 测试网络连通性");
    match manager.check_network() {
        Ok((duration, ip, domain)) => {
            println!("[成功] 网络连通性测试通过");
            println!("[信息]   响应时间: {:?}", duration);
            println!("[信息]   连接地址: {}:{}", ip, domain.unwrap_or_default());
            test_passed += 1;
        }
        Err(e) => {
            println!("[警告] 网络连通性测试失败: {}", e);
        }
    }

    println!("\n[测试 8] 测试断开连接");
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

    println!("\n[测试 9] 测试 connect_smart_with_retry");
    std::thread::sleep(Duration::from_secs(2));
    
    let config = WifiConfig {
        ssid: TEST_SSID.to_string(),
        password: TEST_PASSWORD.to_string(),
    };
    
    let (sender2, receiver2) = channel();
    
    match manager.connect_smart_with_retry(&sender2, &config, 1) {
        Ok(_) => {
            println!("[成功] connect_smart_with_retry 连接成功");
            test_passed += 1;
        }
        Err(e) => {
            println!("[错误] connect_smart_with_retry 连接失败: {}", e);
            test_failed += 1;
        }
    }

    while let Ok(event) = receiver2.try_recv() {
        println!("[日志] {:?}", event);
    }

    println!("\n[测试 10] 清理 - 断开并删除配置文件");
    let _ = manager.disconnect();
    if let Err(e) = manager.delete_profile(TEST_SSID) {
        println!("[信息] 配置文件清理: {}", e);
    } else {
        println!("[成功] 配置文件已清理");
        test_passed += 1;
    }

    println!("\n[信息] ========================================");
    println!("[信息]     测试结果统计");
    println!("[信息] ========================================");
    println!("[信息] 通过的测试: {}", test_passed);
    println!("[信息] 失败的测试: {}", test_failed);
    
    if test_failed == 0 {
        println!("\n[成功] 所有测试通过！");
        0
    } else {
        println!("\n[警告] 部分测试失败");
        1
    }
}
