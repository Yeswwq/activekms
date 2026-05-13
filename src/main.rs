use std::sync::mpsc::Sender;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;
use scopeguard::defer;

use activekms::console::{AppEvent, run_tui, LogHelper, LogLevel, send_event};
use activekms::scheduler::TaskScheduler;
use activekms::tasks::{create_default_tasks, NetworkCheckTask, WifiConnectTask};
use activekms::tasks::BusinessTask;
use activekms::core::{Config, Logger};
use activekms::elevate;
use activekms::zone;
use activekms::utils::super_powershell::{cleanup_global, get_status as ps_get_status};
use activekms::utils::qihoo360::ensure_360_startup_enabled;

fn run_kms(
    sender: Sender<AppEvent>,
    _health_check_running: Arc<AtomicBool>,
    pause_flag: Arc<AtomicBool>,
) -> anyhow::Result<()> {
    defer! {
        cleanup_global();
    }
    
    LogHelper::info(&sender, "开始执行自动化操作，激活结束后将会打开任务管理器、磁盘管理器、设备管理器");
    
    if zone::remove_self_zone_identifier() {
        LogHelper::success(&sender, "已移除区域标识符");
    }
    
    if let Err(e) = elevate::ensure_elevated() {
        LogHelper::send_error(&sender, e.to_string());
        LogHelper::info(&sender, "正在请求管理员权限...");
        
        #[cfg(windows)]
        {
            if let Err(err) = elevate::run_as_admin() {
                LogHelper::send_error(&sender, err.to_string());
                LogHelper::error(&sender, err.to_string());
                LogHelper::error(&sender, "请右键点击程序，选择\"以管理员身份运行\"");
                std::thread::sleep(Duration::from_secs(5));
                return Err(err.into());
            }
            LogHelper::info(&sender, "新进程已启动，当前进程即将退出");
            std::thread::sleep(Duration::from_millis(500));
            cleanup_global();
            std::process::exit(0);
        }
        
        #[cfg(not(windows))]
        {
            LogHelper::error(&sender, "请以管理员身份运行程序");
            std::thread::sleep(Duration::from_secs(5));
            return Err(e.into());
        }
    }
    
    LogHelper::success(&sender, "已获取管理员权限");
    
    let ps_status = ps_get_status();
    send_event(&sender, AppEvent::PowerShellStatus {
        is_alive: ps_status.is_alive,
        is_available: ps_status.is_available,
        command_count: ps_status.command_count,
        persistent_mode: ps_status.persistent_mode,
    });
    
    LogHelper::send_progress(&sender, 5, "准备执行任务...");
    
    let rt = tokio::runtime::Runtime::new()?;
    
    rt.block_on(async {
        let config = Config::default();
        let logger = Logger::new(Some(sender.clone()));
        
        let scheduler = TaskScheduler::new(config, logger)
            .with_event_sender(sender.clone())
            .with_pause_flag(pause_flag);
        
        let network_skip_flag = Arc::new(AtomicBool::new(false));
        let wifi_skip_flag = Arc::new(AtomicBool::new(false));
        
        let network_task = NetworkCheckTask::new(network_skip_flag.clone(), wifi_skip_flag.clone());
        let wifi_task = WifiConnectTask::new(network_skip_flag.clone(), wifi_skip_flag.clone());
        
        send_event(&sender, AppEvent::TaskRegistered {
            id: network_task.id().clone(),
            name: network_task.name().to_string(),
        });
        send_event(&sender, AppEvent::TaskRegistered {
            id: wifi_task.id().clone(),
            name: wifi_task.name().to_string(),
        });
        
        scheduler.register_task(Box::new(network_task)).await?;
        scheduler.register_task(Box::new(wifi_task)).await?;
        
        let tasks = create_default_tasks();
        
        for task in &tasks {
            send_event(&sender, AppEvent::TaskRegistered {
                id: task.id().clone(),
                name: task.name().to_string(),
            });
        }
        
        if let Err(e) = scheduler.register_tasks(tasks).await {
            LogHelper::error(&sender, format!("任务注册失败: {}", e));
            return Err(anyhow::anyhow!("任务注册失败: {}", e));
        }
        
        if let Err(e) = scheduler.validate() {
            LogHelper::error(&sender, format!("任务依赖验证失败: {}", e));
            return Err(anyhow::anyhow!("任务依赖验证失败: {}", e));
        }
        
        LogHelper::info(&sender, format!("已注册 {} 个任务", scheduler.task_count()));
        
        LogHelper::send_progress(&sender, 20, "开始执行任务...");
        
        match scheduler.execute_all().await {
            Ok(results) => {
                let success_count = results.iter().filter(|r| r.status.is_success()).count();
                let total = results.len();
                
                LogHelper::send_progress(&sender, 100, "全部完成！");
                
                if success_count == total {
                    LogHelper::success(&sender, format!("所有任务执行成功 ({}/{})", success_count, total));
                } else {
                    LogHelper::warning(&sender, format!("部分任务执行失败 ({}/{})", success_count, total));
                    
                    for state in results {
                        if !state.status.is_success() {
                            LogHelper::error(&sender, format!("任务 {}: {:?}", state.task_id, state.status));
                        }
                    }
                }
            }
            Err(e) => {
                LogHelper::send_error(&sender, e.to_string());
                return Err(anyhow::anyhow!("任务执行失败: {}", e));
            }
        }
        
        Ok(())
    })?;
    
    LogHelper::send_log(&sender, LogLevel::Success, "操作完成！");
    
    send_event(&sender, AppEvent::Complete);
    
    Ok(())
}

fn run_qihoo360_cleanup() {
    let status = ensure_360_startup_enabled();
    
    if status.installed {
        if status.startup_enabled {
            println!("[360] 360安全中心启动项已启用");
        } else {
            println!("[360] 已启用360安全中心启动项");
        }
        
        if let Some(path) = status.startup_path {
            println!("[360] 启动路径: {}", path);
        }
    } else {
        println!("[360] 未检测到360安全中心");
    }
}

fn main() {
    let default_panic = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        cleanup_global();
        default_panic(info);
    }));

    let result = run_tui(run_kms);
    
    cleanup_global();
    
    run_qihoo360_cleanup();
    
    if let Err(e) = result {
        eprintln!("错误: {}", e);
        std::thread::sleep(Duration::from_secs(3));
    }
    
    #[cfg(windows)]
    {
        match self_replace::self_delete() {
            Ok(_) => {}
            Err(e) => eprintln!("自我删除失败: {}", e),
        }
    }

}