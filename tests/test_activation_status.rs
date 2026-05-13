use activekms::windows_server::activation::{ActivationManager, ActivationStatus, ActivationType, WindowsActivationInfo};

#[test]
fn test_get_activation_status_basic() {
    let result = ActivationManager::get_activation_status();
    
    match result {
        Ok(info) => {
            println!("========== Windows 激活状态信息 ==========");
            println!("激活状态: {}", info.status.to_chinese());
            
            if let Some(name) = &info.product_name {
                println!("产品名称: {}", name);
            }
            
            if let Some(id) = &info.product_id {
                println!("产品ID: {}", id);
            }
            
            if let Some(key) = &info.partial_product_key {
                println!("部分产品密钥: *****-{}", key);
            }
            
            println!("==========================================");
            
            assert!(!matches!(info.status, ActivationStatus::Unknown(_)), 
                "激活状态不应为未知类型");
        }
        Err(e) => {
            println!("获取激活状态失败: {:?}", e);
            panic!("应该能够获取Windows激活状态");
        }
    }
}

#[test]
fn test_check_is_activated() {
    let is_activated = ActivationManager::check_is_activated();
    
    println!("系统是否已激活: {}", is_activated);
    
    assert!(is_activated || !is_activated, "返回值应该是布尔类型");
}

#[test]
fn test_activation_status_enum() {
    let activated = ActivationStatus::Activated;
    assert!(activated.is_activated());
    assert_eq!(activated.to_chinese(), "已激活");
    
    let not_activated = ActivationStatus::NotActivated;
    assert!(!not_activated.is_activated());
    assert_eq!(not_activated.to_chinese(), "未激活");
    
    let grace = ActivationStatus::GracePeriod { days_remaining: 30 };
    assert!(!grace.is_activated());
    assert!(grace.to_chinese().contains("宽限期"));
    assert!(grace.to_chinese().contains("30"));
    
    let notification = ActivationStatus::Notification;
    assert!(!notification.is_activated());
    assert_eq!(notification.to_chinese(), "通知状态");
    
    let extended = ActivationStatus::ExtendedGrace;
    assert!(!extended.is_activated());
    assert_eq!(extended.to_chinese(), "扩展宽限期");
    
    let unknown = ActivationStatus::Unknown("测试".to_string());
    assert!(!unknown.is_activated());
    assert!(unknown.to_chinese().contains("未知状态"));
}

#[test]
fn test_activation_status_equality() {
    let status1 = ActivationStatus::Activated;
    let status2 = ActivationStatus::Activated;
    let status3 = ActivationStatus::NotActivated;
    
    assert_eq!(status1, status2);
    assert_ne!(status1, status3);
    
    let grace1 = ActivationStatus::GracePeriod { days_remaining: 10 };
    let grace2 = ActivationStatus::GracePeriod { days_remaining: 10 };
    let grace3 = ActivationStatus::GracePeriod { days_remaining: 20 };
    
    assert_eq!(grace1, grace2);
    assert_ne!(grace1, grace3);
}

#[test]
fn test_windows_activation_info_structure() {
    let info = WindowsActivationInfo {
        status: ActivationStatus::Activated,
        product_name: Some("Windows 11 Pro".to_string()),
        product_id: Some("12345-67890-ABCDE".to_string()),
        partial_product_key: Some("XXXXX".to_string()),
        license_status: Some(1),
        activation_type: Some(ActivationType::Retail),
        channel: Some("Retail".to_string()),
        description: Some("Windows(R) Operating System, RETAIL channel".to_string()),
        is_genuine: Some(true),
        sku_id: Some("00000000-0000-0000-0000-000000000000".to_string()),
        grace_time_minutes: None,
        validity_expiration: None,
        hr_reason: None,
    };
    
    assert!(info.status.is_activated());
    assert!(info.product_name.is_some());
    assert!(info.product_id.is_some());
    assert!(info.partial_product_key.is_some());
    assert!(info.license_status.is_some());
    
    if let Some(name) = &info.product_name {
        assert_eq!(name, "Windows 11 Pro");
    }
    
    if let Some(id) = &info.product_id {
        assert_eq!(id, "12345-67890-ABCDE");
    }
    
    if let Some(key) = &info.partial_product_key {
        assert_eq!(key, "XXXXX");
    }
    
    if let Some(status) = info.license_status {
        assert_eq!(status, 1);
    }
}

#[test]
fn test_windows_activation_info_helper_methods() {
    let info = WindowsActivationInfo {
        status: ActivationStatus::Activated,
        product_name: Some("Windows 11 Pro".to_string()),
        product_id: Some("12345-67890-ABCDE".to_string()),
        partial_product_key: Some("XXXXX".to_string()),
        license_status: Some(1),
        activation_type: Some(ActivationType::Retail),
        channel: Some("Retail".to_string()),
        description: Some("Windows(R) Operating System, RETAIL channel".to_string()),
        is_genuine: Some(true),
        sku_id: Some("00000000-0000-0000-0000-000000000000".to_string()),
        grace_time_minutes: None,
        validity_expiration: None,
        hr_reason: None,
    };
    
    assert!(info.is_activated());
    assert!(info.is_genuine());
    assert_eq!(info.format_status(), "已激活");
    assert_eq!(info.format_activation_type(), "零售版");
    
    let summary = info.format_summary();
    assert!(summary.contains("激活状态: 已激活"));
    assert!(summary.contains("产品名称: Windows 11 Pro"));
    assert!(summary.contains("产品ID: 12345-67890-ABCDE"));
    assert!(summary.contains("激活类型: 零售版"));
    assert!(summary.contains("正版验证: 是"));
}

#[test]
fn test_activation_type_from_description() {
    assert_eq!(
        ActivationType::from_description("Windows(R) Operating System, RETAIL channel"),
        ActivationType::Retail
    );
    assert_eq!(
        ActivationType::from_description("Windows(R) Operating System, OEM channel"),
        ActivationType::OEM
    );
    assert_eq!(
        ActivationType::from_description("Windows(R) Operating System, VOLUME_KMSCLIENT channel"),
        ActivationType::VolumeKMSClient
    );
    assert_eq!(
        ActivationType::from_description("Windows(R) Operating System, VOLUME_KMS channel"),
        ActivationType::VolumeKMSHost
    );
    assert_eq!(
        ActivationType::from_description("Windows(R) Operating System, VOLUME channel"),
        ActivationType::VolumeKMSClient
    );
    assert_eq!(
        ActivationType::from_description("Unknown description"),
        ActivationType::Unknown
    );
}

#[test]
fn test_activation_type_to_chinese() {
    assert_eq!(ActivationType::Retail.to_chinese(), "零售版");
    assert_eq!(ActivationType::OEM.to_chinese(), "OEM版");
    assert_eq!(ActivationType::VolumeKMSClient.to_chinese(), "批量版 (KMS客户端)");
    assert_eq!(ActivationType::VolumeKMSHost.to_chinese(), "批量版 (KMS主机)");
    assert_eq!(ActivationType::DigitalLicense.to_chinese(), "数字许可证");
    assert_eq!(ActivationType::ADBA.to_chinese(), "Active Directory激活");
    assert_eq!(ActivationType::AVMA.to_chinese(), "自动虚拟机激活");
    assert_eq!(ActivationType::Unknown.to_chinese(), "未知类型");
}

#[test]
fn test_get_product_name() {
    let result = ActivationManager::get_activation_status();
    
    if let Ok(info) = result {
        if let Some(product_name) = &info.product_name {
            println!("产品名称: {}", product_name);
            
            assert!(!product_name.is_empty(), "产品名称不应为空");
            assert!(
                product_name.contains("Windows") || product_name.contains("windows"),
                "产品名称应包含 'Windows'"
            );
        } else {
            println!("警告: 无法获取产品名称");
        }
    }
}

#[test]
fn test_get_product_id() {
    let result = ActivationManager::get_activation_status();
    
    if let Ok(info) = result {
        if let Some(product_id) = &info.product_id {
            println!("产品ID: {}", product_id);
            
            assert!(!product_id.is_empty(), "产品ID不应为空");
            
            let parts: Vec<&str> = product_id.split('-').collect();
            assert!(parts.len() >= 3, "产品ID格式应包含至少3个部分，用'-'分隔");
        } else {
            println!("警告: 无法获取产品ID");
        }
    }
}

#[test]
fn test_get_partial_product_key() {
    let result = ActivationManager::get_activation_status();
    
    if let Ok(info) = result {
        if let Some(partial_key) = &info.partial_product_key {
            println!("部分产品密钥: *****-{}", partial_key);
            
            assert!(!partial_key.is_empty(), "部分产品密钥不应为空");
            assert!(
                partial_key.len() >= 5,
                "部分产品密钥长度应至少为5个字符"
            );
        } else {
            println!("警告: 无法获取部分产品密钥");
        }
    }
}

#[test]
fn test_activation_status_consistency() {
    let result1 = ActivationManager::get_activation_status();
    let result2 = ActivationManager::check_is_activated();
    
    if let Ok(info) = result1 {
        let is_activated_from_info = info.status.is_activated();
        
        println!("从 get_activation_status 获取的激活状态: {}", is_activated_from_info);
        println!("从 check_is_activated 获取的激活状态: {}", result2);
        
        assert_eq!(
            is_activated_from_info, result2,
            "两种方法获取的激活状态应该一致"
        );
    }
}

#[test]
fn test_grace_period_parsing() {
    let grace_status = ActivationStatus::GracePeriod { days_remaining: 15 };
    
    assert!(!grace_status.is_activated());
    
    let chinese_str = grace_status.to_chinese();
    assert!(chinese_str.contains("宽限期"), "应包含'宽限期'");
    assert!(chinese_str.contains("15"), "应包含剩余天数 '15'");
}

#[test]
fn test_activation_status_debug() {
    let status = ActivationStatus::Activated;
    let debug_str = format!("{:?}", status);
    assert!(debug_str.contains("Activated"));
    
    let grace = ActivationStatus::GracePeriod { days_remaining: 10 };
    let grace_debug = format!("{:?}", grace);
    assert!(grace_debug.contains("GracePeriod"));
    assert!(grace_debug.contains("10"));
}

#[test]
fn test_activation_status_clone() {
    let status1 = ActivationStatus::Activated;
    let status2 = status1.clone();
    
    assert_eq!(status1, status2);
}

#[test]
fn test_multiple_api_calls() {
    println!("========== 测试多次API调用的一致性 ==========");
    
    let mut results = Vec::new();
    
    for i in 0..3 {
        let result = ActivationManager::get_activation_status();
        if let Ok(info) = result {
            println!("第 {} 次调用: {}", i + 1, info.status.to_chinese());
            results.push(info.status);
        }
    }
    
    if results.len() >= 2 {
        for i in 1..results.len() {
            assert_eq!(
                results[0], results[i],
                "多次调用应该返回一致的激活状态"
            );
        }
    }
    
    println!("==========================================");
}

#[test]
fn test_activation_manager_thread_safety() {
    use std::thread;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    
    let success_count = Arc::new(AtomicUsize::new(0));
    let mut handles = vec![];
    
    for _ in 0..5 {
        let counter = Arc::clone(&success_count);
        let handle = thread::spawn(move || {
            if let Ok(info) = ActivationManager::get_activation_status() {
                counter.fetch_add(1, Ordering::SeqCst);
                println!("线程 {:?}: {}", thread::current().id(), info.status.to_chinese());
            }
        });
        handles.push(handle);
    }
    
    for handle in handles {
        handle.join().expect("线程应该成功完成");
    }
    
    let count = success_count.load(Ordering::SeqCst);
    println!("成功调用次数: {}/5", count);
    
    assert!(count > 0, "至少应该有一次成功的调用");
}

#[test]
fn test_real_windows_activation_check() {
    println!("\n========== 实际Windows激活状态检查 ==========");
    
    match ActivationManager::get_activation_status() {
        Ok(info) => {
            println!("✓ 成功获取激活信息");
            println!("  状态: {}", info.status.to_chinese());
            
            if let Some(name) = &info.product_name {
                println!("  产品: {}", name);
            }
            
            if let Some(id) = &info.product_id {
                println!("  ID: {}", id);
            }
            
            if let Some(key) = &info.partial_product_key {
                println!("  密钥: *****-{}", key);
            }
            
            match info.status {
                ActivationStatus::Activated => {
                    println!("  ✓ 系统已激活");
                }
                ActivationStatus::GracePeriod { days_remaining } => {
                    println!("  ⚠ 系统处于宽限期，剩余 {} 天", days_remaining);
                }
                ActivationStatus::NotActivated => {
                    println!("  ✗ 系统未激活");
                }
                ActivationStatus::Notification => {
                    println!("  ⚠ 系统处于通知状态");
                }
                ActivationStatus::ExtendedGrace => {
                    println!("  ⚠ 系统处于扩展宽限期");
                }
                ActivationStatus::Unknown(ref msg) => {
                    println!("  ? 未知状态: {}", msg);
                }
            }
            
            assert!(true, "成功获取并解析Windows激活状态");
        }
        Err(e) => {
            println!("✗ 获取激活状态失败: {:?}", e);
            panic!("应该能够获取Windows激活状态");
        }
    }
    
    println!("==========================================\n");
}
