use activekms::windows_server::audio::{AudioHandle, enumerate_audio_devices};

fn main() {
    println!("=== 简单音频设备测试 ===\n");
    
    println!("测试1: 创建音频句柄");
    let handle = match AudioHandle::new() {
        Ok(h) => {
            println!("✓ 音频句柄创建成功\n");
            h
        }
        Err(e) => {
            println!("✗ 音频句柄创建失败: {}", e);
            return;
        }
    };
    
    println!("测试2: 枚举音频设备");
    match enumerate_audio_devices(&handle) {
        Ok(devices) => {
            println!("✓ 成功枚举到 {} 个音频设备\n", devices.len());
            
            for (idx, device) in devices.iter().enumerate() {
                println!("设备 {}:", idx + 1);
                println!("  ID: {}", device.id);
                println!("  名称: {}", device.name);
                println!("  状态: {:?}", device.state);
                println!("  类型: {:?}\n", device.device_type);
            }
        }
        Err(e) => {
            println!("✗ 设备枚举失败: {}", e);
        }
    }
    
    println!("=== 测试完成 ===");
}
