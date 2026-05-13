use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use activekms::windows_server::audio::{
    AudioHandle, AudioDeviceType, ChannelTestConfig,
    set_default_audio_device_by_type, test_all_audio_devices,
};
use activekms::console::AppEvent;

fn main() {
    println!("[信息] ========================================");
    println!("[信息]     音频设备完整测试程序");
    println!("[信息] ========================================\n");

    let exit_code = run_audio_test();

    println!("\n[信息] ========================================");
    println!("[信息]     测试程序执行完毕");
    println!("[信息] ========================================");
    
    std::process::exit(exit_code);
}

fn run_audio_test() -> i32 {
    println!("[信息] 步骤 1: 打开Windows声音控制面板");
    match open_sound_control_panel() {
        Ok(_) => println!("[成功] 声音控制面板已打开"),
        Err(e) => println!("[警告] 打开声音控制面板失败: {}", e),
    }
    
    std::thread::sleep(Duration::from_secs(1));
    
    println!("\n[信息] 步骤 2: 创建音频句柄");
    let handle = match AudioHandle::new() {
        Ok(h) => {
            println!("[成功] 音频句柄创建成功");
            h
        }
        Err(e) => {
            println!("[错误] 音频句柄创建失败: {}", e);
            return 1;
        }
    };
    
    println!("\n[信息] 步骤 3: 设置板载声卡为默认播放设备");
    match set_default_audio_device_by_type(&handle, AudioDeviceType::OnboardSoundCard) {
        Ok(_) => println!("[成功] 板载声卡已设置为默认播放设备"),
        Err(e) => {
            println!("[警告] 设置板载声卡为默认设备失败: {}", e);
            println!("[信息] 将使用当前默认设备继续测试");
        }
    }
    
    std::thread::sleep(Duration::from_millis(500));
    
    println!("\n[信息] 步骤 4: 配置测试参数");
    let config = ChannelTestConfig {
        device_id: None,
        start_frequency: 20.0,
        end_frequency: 20000.0,
        duration_ms: 5000,
        test_left: true,
        test_right: true,
        volume: 0.5,
    };
    
    println!("[信息] 测试频率范围: {} Hz - {} Hz", config.start_frequency, config.end_frequency);
    println!("[信息] 测试时长: {} ms", config.duration_ms);
    println!("[信息] 测试音量: {}%", (config.volume * 100.0) as u32);
    println!("[信息] 测试声道: 左声道={}, 右声道={}", config.test_left, config.test_right);
    
    println!("\n[信息] 步骤 5: 开始测试所有音频设备");
    let (sender, _receiver) = mpsc::channel::<AppEvent>();
    match test_all_audio_devices(&handle, config, &sender) {
        Ok(results) => {
            println!("[成功] 所有设备测试完成，共 {} 个设备", results.len());
            
            let success_count = results.iter()
                .filter(|r| r.left_channel_working && r.right_channel_working)
                .count();
            
            println!("[信息] 测试结果: {}/{} 设备正常", success_count, results.len());
            
            if success_count == results.len() {
                println!("[成功] 所有设备测试通过！");
                0
            } else {
                println!("[警告] 部分设备测试未通过");
                0
            }
        }
        Err(e) => {
            println!("[错误] 测试失败: {}", e);
            1
        }
    }
}

fn open_sound_control_panel() -> Result<(), String> {
    println!("[信息] 执行命令: rundll32.exe shell32.dll,Control_RunDLL mmsys.cpl");
    
    Command::new("rundll32.exe")
        .args(["shell32.dll,Control_RunDLL", "mmsys.cpl"])
        .spawn()
        .map_err(|e| format!("执行命令失败: {}", e))?;
    
    Ok(())
}
