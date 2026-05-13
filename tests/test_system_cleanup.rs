use std::sync::mpsc;
use std::time::Duration;

fn main() {
    println!("========================================");
    println!("    系统清理模块测试 (PowerShell 进程复用)");
    println!("========================================\n");

    check_admin_privileges();
    println!();

    test_event_logs_with_powershell();
    println!();
    
    test_temp_files_with_native_api();
    println!();
    
    test_recycle_bin_with_native_api();
}

fn check_admin_privileges() {
    println!("[检查] 管理员权限");
    
    let powershell = activekms::utils::super_powershell::PowerShell::global();
    let mut ps = powershell.lock().unwrap();
    
    let result = ps.execute_with_timeout(
        "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)",
        Duration::from_secs(5)
    );
    
    match result {
        Ok(output) => {
            let is_admin = output.output.trim().to_lowercase() == "true";
            if is_admin {
                println!("  状态: 已获取管理员权限");
            } else {
                println!("  状态: 未获取管理员权限（部分测试可能失败）");
            }
        }
        Err(e) => {
            println!("  错误: {}", e);
        }
    }
}

fn test_event_logs_with_powershell() {
    println!("[测试 1] 事件日志清理 (PowerShell 进程复用)");
    
    use activekms::windows_server::SystemCleaner;
    
    let (sender, receiver) = mpsc::channel();
    let cleaner = SystemCleaner::new();
    
    let start = std::time::Instant::now();
    let result = cleaner.clear_event_logs(&sender);
    let elapsed = start.elapsed();
    
    println!("  总耗时: {:.2}s", elapsed.as_secs_f64());
    
    print_tui_logs(receiver);
    
    match result {
        Ok((cleared, failed)) => {
            println!("  结果: 清理 {} 个, 跳过 {} 个", cleared, failed);
            println!("  状态: 成功");
        }
        Err(e) => {
            println!("  错误: {}", e);
        }
    }
}

fn test_temp_files_with_native_api() {
    println!("[测试 2] 临时文件清理 (Windows 原生 API)");
    
    use activekms::windows_server::SystemCleaner;
    
    let (sender, receiver) = mpsc::channel();
    let cleaner = SystemCleaner::new();
    
    let start = std::time::Instant::now();
    let result = cleaner.clear_temp_files(&sender);
    let elapsed = start.elapsed();
    
    println!("  总耗时: {:.2}s", elapsed.as_secs_f64());
    
    print_tui_logs(receiver);
    
    match result {
        Ok((cleared, failed)) => {
            println!("  结果: 清理 {} 个, 跳过 {} 个", cleared, failed);
            println!("  状态: 成功");
        }
        Err(e) => {
            println!("  错误: {}", e);
        }
    }
}

fn test_recycle_bin_with_native_api() {
    println!("[测试 3] 回收站清理 (Windows 原生 API)");
    
    use activekms::windows_server::SystemCleaner;
    
    let (sender, receiver) = mpsc::channel();
    let cleaner = SystemCleaner::new();
    
    let start = std::time::Instant::now();
    let result = cleaner.clear_recycle_bin(&sender);
    let elapsed = start.elapsed();
    
    println!("  总耗时: {:.2}s", elapsed.as_secs_f64());
    
    print_tui_logs(receiver);
    
    match result {
        Ok(_) => {
            println!("  状态: 成功");
        }
        Err(e) => {
            println!("  错误: {}", e);
        }
    }
}

fn print_tui_logs(receiver: mpsc::Receiver<activekms::console::AppEvent>) {
    use activekms::console::AppEvent;
    
    while let Ok(event) = receiver.try_recv() {
        match event {
            AppEvent::Log(message) => {
                println!("  {}", message);
            }
            AppEvent::Progress(percent, label) => {
                println!("  [进度] {}% - {}", percent, label);
            }
            AppEvent::Error(error) => {
                println!("  [错误] {}", error);
            }
            _ => {}
        }
    }
}
