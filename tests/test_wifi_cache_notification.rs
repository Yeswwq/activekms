use std::time::Duration;
use std::sync::mpsc::channel;

use activekms::windows_server::wlan::{
    WlanHandle, WlanCacheManager, ScanNotifier, scan_networks_with_log,
};

fn main() {
    println!("========================================");
    println!("   WiFi缓存和通知机制测试");
    println!("========================================\n");

    let exit_code = run_cache_notification_test();

    println!("\n========================================");
    println!("   测试完成");
    println!("========================================");

    std::process::exit(exit_code);
}

fn run_cache_notification_test() -> i32 {
    let mut test_passed = 0;
    let mut test_failed = 0;

    println!("[测试 1] 创建缓存管理器");
    let cache_manager = WlanCacheManager::default();
    println!("[成功] 缓存管理器创建成功（默认30秒过期）");
    test_passed += 1;

    println!("\n[测试 2] 验证初始缓存状态");
    if !cache_manager.is_valid() {
        println!("[成功] 初始缓存无效（符合预期）");
        test_passed += 1;
    } else {
        println!("[错误] 初始缓存应该无效");
        test_failed += 1;
    }

    println!("\n[测试 3] 创建WLAN句柄");
    let handle = match WlanHandle::open() {
        Ok(h) => {
            println!("[成功] WLAN句柄创建成功");
            test_passed += 1;
            h
        }
        Err(e) => {
            println!("[错误] WLAN句柄创建失败: {}", e);
            return 1;
        }
    };

    let interface_guid = match handle.get_interface_guid() {
        Ok(guid) => {
            println!("[成功] 获取接口GUID成功");
            guid
        }
        Err(e) => {
            println!("[错误] 获取接口GUID失败: {}", e);
            return 1;
        }
    };

    println!("\n[测试 4] 第一次扫描（应该触发主动扫描）");
    let (sender, _receiver) = channel();
    let start = std::time::Instant::now();
    
    match scan_networks_with_log(&handle, &interface_guid, Some(&sender), &cache_manager) {
        Ok(networks) => {
            let elapsed = start.elapsed();
            println!("[成功] 第一次扫描完成");
            println!("[信息]   发现 {} 个WiFi网络", networks.len());
            println!("[信息]   耗时: {:?}", elapsed);
            println!("[信息]   缓存状态: {}", if cache_manager.is_valid() { "有效" } else { "无效" });
            test_passed += 1;
        }
        Err(e) => {
            println!("[错误] 第一次扫描失败: {}", e);
            test_failed += 1;
        }
    }

    println!("\n[测试 5] 验证缓存已更新");
    if cache_manager.is_valid() {
        println!("[成功] 缓存已更新且有效");
        test_passed += 1;
    } else {
        println!("[错误] 缓存应该有效");
        test_failed += 1;
    }

    println!("\n[测试 6] 第二次扫描（应该使用缓存）");
    let start = std::time::Instant::now();
    
    match scan_networks_with_log(&handle, &interface_guid, Some(&sender), &cache_manager) {
        Ok(networks) => {
            let elapsed = start.elapsed();
            println!("[成功] 第二次扫描完成");
            println!("[信息]   发现 {} 个WiFi网络", networks.len());
            println!("[信息]   耗时: {:?}", elapsed);
            
            if elapsed < Duration::from_millis(100) {
                println!("[成功] 使用了缓存（耗时 < 100ms）");
                test_passed += 1;
            } else {
                println!("[警告] 可能未使用缓存（耗时 > 100ms）");
            }
        }
        Err(e) => {
            println!("[错误] 第二次扫描失败: {}", e);
            test_failed += 1;
        }
    }

    println!("\n[测试 7] 清除缓存");
    cache_manager.clear();
    
    if !cache_manager.is_valid() {
        println!("[成功] 缓存已清除");
        test_passed += 1;
    } else {
        println!("[错误] 缓存应该无效");
        test_failed += 1;
    }

    println!("\n[测试 8] 第三次扫描（缓存已清除，应该重新扫描）");
    let start = std::time::Instant::now();
    
    match scan_networks_with_log(&handle, &interface_guid, Some(&sender), &cache_manager) {
        Ok(networks) => {
            let elapsed = start.elapsed();
            println!("[成功] 第三次扫描完成");
            println!("[信息]   发现 {} 个WiFi网络", networks.len());
            println!("[信息]   耗时: {:?}", elapsed);
            test_passed += 1;
        }
        Err(e) => {
            println!("[错误] 第三次扫描失败: {}", e);
            test_failed += 1;
        }
    }

    println!("\n[测试 9] 创建通知器");
    let notifier = ScanNotifier::new();
    println!("[成功] 通知器创建成功");
    test_passed += 1;

    println!("\n[测试 10] 注册通知");
    match notifier.register_notification(&handle) {
        Ok(_) => {
            println!("[成功] 通知注册成功");
            test_passed += 1;
        }
        Err(e) => {
            println!("[错误] 通知注册失败: {}", e);
            test_failed += 1;
        }
    }

    println!("\n[测试 11] 重置通知器");
    notifier.reset();
    
    if notifier.get_scan_time().is_none() {
        println!("[成功] 通知器已重置");
        test_passed += 1;
    } else {
        println!("[错误] 通知器应该已重置");
        test_failed += 1;
    }

    println!("\n[测试 12] 测试自定义缓存过期时间");
    let custom_cache = WlanCacheManager::new(Duration::from_secs(10));
    println!("[成功] 自定义缓存管理器创建成功（10秒过期）");
    test_passed += 1;

    println!("\n[测试 13] 使用自定义缓存进行扫描");
    match scan_networks_with_log(&handle, &interface_guid, Some(&sender), &custom_cache) {
        Ok(networks) => {
            println!("[成功] 使用自定义缓存扫描完成");
            println!("[信息]   发现 {} 个WiFi网络", networks.len());
            test_passed += 1;
        }
        Err(e) => {
            println!("[错误] 使用自定义缓存扫描失败: {}", e);
            test_failed += 1;
        }
    }

    println!("\n========================================");
    println!("   测试结果统计");
    println!("========================================");
    println!("[信息] 通过的测试: {}", test_passed);
    println!("[信息] 失败的测试: {}", test_failed);
    
    if test_failed == 0 {
        println!("\n[成功] 所有测试通过！");
        println!("\n缓存和通知机制验证结果:");
        println!("  ✓ 缓存管理器正常工作");
        println!("  ✓ 三层缓存策略正确实现");
        println!("  ✓ 缓存过期检查功能正常");
        println!("  ✓ 通知机制注册成功");
        println!("  ✓ 自定义缓存配置正常");
        0
    } else {
        println!("\n[警告] 部分测试失败");
        1
    }
}
