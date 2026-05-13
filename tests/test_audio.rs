use activekms::windows_server::audio::{
    AudioHandle, enumerate_audio_devices, AudioDeviceType,
    test_audio_channels, ChannelTestConfig,
};

fn main() {
    println!("=== 音频模块完整测试 ===\n");
    
    test_audio_handle_creation();
    test_device_enumeration();
    test_device_type_identification();
    test_channel_test();
    
    println!("\n=== 测试完成 ===");
}

fn test_audio_handle_creation() {
    println!("测试1: 创建音频句柄");
    match AudioHandle::new() {
        Ok(_handle) => {
            println!("✓ 音频句柄创建成功");
        }
        Err(e) => {
            println!("✗ 音频句柄创建失败: {}", e);
        }
    }
    println!();
}

fn test_device_enumeration() {
    println!("测试2: 枚举音频设备");
    
    let handle = match AudioHandle::new() {
        Ok(h) => h,
        Err(e) => {
            println!("✗ 无法创建音频句柄: {}", e);
            return;
        }
    };
    
    match enumerate_audio_devices(&handle) {
        Ok(devices) => {
            println!("✓ 成功枚举到 {} 个音频设备\n", devices.len());
            
            for (idx, device) in devices.iter().enumerate() {
                println!("设备 {}:", idx + 1);
                println!("  ID: {}", device.id);
                println!("  名称: {}", device.name);
                println!("  描述: {}", device.description);
                println!("  状态: {:?}", device.state);
                println!("  类型: {:?}", device.device_type);
                
                if let Some(ref instance_id) = device.instance_id {
                    println!("  实例ID: {}", instance_id);
                }
                
                if let Some(ref driver) = device.driver {
                    println!("  驱动: {}", driver);
                }
                println!();
            }
        }
        Err(e) => {
            println!("✗ 设备枚举失败: {}", e);
        }
    }
}

fn test_device_type_identification() {
    println!("测试3: 设备类型识别");
    
    let handle = match AudioHandle::new() {
        Ok(h) => h,
        Err(e) => {
            println!("✗ 无法创建音频句柄: {}", e);
            return;
        }
    };
    
    match enumerate_audio_devices(&handle) {
        Ok(devices) => {
            let mut type_counts = std::collections::HashMap::new();
            
            for device in &devices {
                *type_counts.entry(&device.device_type).or_insert(0) += 1;
            }
            
            println!("设备类型统计:");
            println!("  板载声卡: {}", type_counts.get(&AudioDeviceType::OnboardSoundCard).unwrap_or(&0));
            println!("  显卡音频: {}", type_counts.get(&AudioDeviceType::GraphicsCardAudio).unwrap_or(&0));
            println!("  显示器音频: {}", type_counts.get(&AudioDeviceType::MonitorAudio).unwrap_or(&0));
            println!("  USB音频: {}", type_counts.get(&AudioDeviceType::UsbAudio).unwrap_or(&0));
            println!("  蓝牙音频: {}", type_counts.get(&AudioDeviceType::BluetoothAudio).unwrap_or(&0));
            println!("  虚拟音频: {}", type_counts.get(&AudioDeviceType::VirtualAudio).unwrap_or(&0));
            println!("  未知类型: {}", type_counts.get(&AudioDeviceType::Unknown).unwrap_or(&0));
            
            let has_onboard = type_counts.contains_key(&AudioDeviceType::OnboardSoundCard);
            let has_gpu = type_counts.contains_key(&AudioDeviceType::GraphicsCardAudio);
            let has_monitor = type_counts.contains_key(&AudioDeviceType::MonitorAudio);
            
            println!("\n设备识别结果:");
            if has_onboard {
                println!("✓ 检测到板载声卡设备");
            }
            if has_gpu {
                println!("✓ 检测到显卡音频设备");
            }
            if has_monitor {
                println!("✓ 检测到显示器音频设备");
            }
            
            if !has_onboard && !has_gpu && !has_monitor {
                println!("⚠ 未检测到标准音频设备类型");
            }
        }
        Err(e) => {
            println!("✗ 设备枚举失败: {}", e);
        }
    }
    println!();
}

fn test_channel_test() {
    println!("测试4: 左右声道测试");
    
    let handle = match AudioHandle::new() {
        Ok(h) => h,
        Err(e) => {
            println!("✗ 无法创建音频句柄: {}", e);
            return;
        }
    };
    
    let devices = match enumerate_audio_devices(&handle) {
        Ok(d) => d,
        Err(e) => {
            println!("✗ 设备枚举失败: {}", e);
            return;
        }
    };
    
    if devices.is_empty() {
        println!("✗ 没有可用的音频设备");
        return;
    }
    
    println!("找到 {} 个设备，选择板载声卡设备进行测试\n", devices.len());
    
    let active_device = devices.iter()
        .find(|d| d.device_type == AudioDeviceType::OnboardSoundCard && d.state == activekms::windows_server::audio::AudioDeviceState::Active)
        .or_else(|| devices.iter().find(|d| d.state == activekms::windows_server::audio::AudioDeviceState::Active))
        .unwrap_or(&devices[0]);
    
    println!("测试设备: {}", active_device.name);
    println!("设备类型: {:?}\n", active_device.device_type);
    
    let config = ChannelTestConfig {
        device_id: Some(active_device.id.clone()),
        start_frequency: 20.0,
        end_frequency: 20000.0,
        duration_ms: 5000,
        test_left: true,
        test_right: true,
        volume: 1.0,
    };
    
    println!("开始声道测试...");
    println!("  频率范围: {} Hz - {} Hz", config.start_frequency, config.end_frequency);
    println!("  持续时间: {} ms", config.duration_ms);
    println!("  音量: {}%", (config.volume * 100.0) as u32);
    println!();
    
    match test_audio_channels(&handle, config) {
        Ok(result) => {
            println!("测试结果:");
            println!("{}", result.summary());
            
            if result.left_channel_working && result.right_channel_working {
                println!("\n✓ 左右声道测试成功");
            } else {
                println!("\n⚠ 声道测试存在问题");
            }
        }
        Err(e) => {
            println!("✗ 声道测试失败: {}", e);
        }
    }
    println!();
}
