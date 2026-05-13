use std::sync::mpsc::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use activekms::console::{AppEvent, run_tui, LogHelper};

fn test_exit_task(sender: Sender<AppEvent>, health_check_running: Arc<AtomicBool>) -> anyhow::Result<()> {
    LogHelper::info(&sender, "测试自动退出功能...");
    
    // 模拟一些工作
    for i in 1..=3 {
        LogHelper::info(&sender, format!("执行步骤 {}...", i));
        std::thread::sleep(Duration::from_secs(1));
    }
    
    LogHelper::success(&sender, "测试任务完成！");
    
    // 发送完成信号
    if let Err(e) = sender.send(AppEvent::Complete) {
        LogHelper::error(&sender, format!("发送完成信号失败: {}", e));
    }
    
    // 停止健康检查线程
    health_check_running.store(false, Ordering::Relaxed);
    
    Ok(())
}

fn main() {
    println!("启动测试程序...");
    let result = run_tui(test_exit_task);
    
    match result {
        Ok(_) => {
            println!("程序正常退出");
            std::thread::sleep(Duration::from_secs(1));
        }
        Err(e) => {
            eprintln!("错误: {}", e);
            std::thread::sleep(Duration::from_secs(3));
        }
    }
}