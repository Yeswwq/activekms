use super::event::AppEvent;
use super::state::{AppState, SystemInfo};
use super::{LogHelper, send_event};
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::sync::mpsc::{self, Sender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

#[cfg(windows)]
use std::io::IsTerminal;

pub fn run_tui<F>(f: F) -> anyhow::Result<()>
where
    F: FnOnce(Sender<AppEvent>, Arc<AtomicBool>, Arc<AtomicBool>) -> anyhow::Result<()> + Send + 'static,
{
    #[cfg(windows)]
    {
        ensure_console()?;
    }
    
    let mut terminal = setup_terminal()?;
    let result = run_app(&mut terminal, f);
    cleanup_terminal(&mut terminal)?;

    result
}

#[cfg(windows)]
fn ensure_console() -> anyhow::Result<()> {
    if io::stdout().is_terminal() {
        return Ok(());
    }
    
    unsafe {
        use windows::Win32::System::Console::{AttachConsole, AllocConsole, ATTACH_PARENT_PROCESS};
        
        if AttachConsole(ATTACH_PARENT_PROCESS).is_ok() {
            return Ok(());
        }
        
        AllocConsole()?;
    }
    
    Ok(())
}

fn setup_terminal() -> anyhow::Result<Terminal<CrosstermBackend<io::Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let terminal = Terminal::new(backend)?;
    Ok(terminal)
}

fn cleanup_terminal(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> anyhow::Result<()> {
    let _ = disable_raw_mode();
    let _ = execute!(
        io::stdout(),
        LeaveAlternateScreen,
        DisableMouseCapture
    );
    let _ = terminal.show_cursor();
    Ok(())
}

fn run_app<F>(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    f: F,
) -> anyhow::Result<()>
where
    F: FnOnce(Sender<AppEvent>, Arc<AtomicBool>, Arc<AtomicBool>) -> anyhow::Result<()> + Send + 'static,
{
    let (sender, receiver) = mpsc::channel();
    let health_check_running = Arc::new(AtomicBool::new(true));
    let pause_flag = Arc::new(AtomicBool::new(false));

    let sender_for_task = sender.clone();
    let sender_for_app = sender.clone();
    let running_clone = health_check_running.clone();
    let pause_flag_clone = pause_flag.clone();
    let handle = thread::spawn(move || {
        if let Err(e) = f(sender_for_task, running_clone, pause_flag_clone) {
            send_event(&sender, AppEvent::Error(e.to_string()));
            LogHelper::error(&sender, format!("后台任务错误: {}", e));
        }
    });

    let system_info = get_system_info();
    let mut app = AppState::new(receiver, sender_for_app, system_info);
    app.pause_flag = pause_flag;

    let result = run_event_loop(terminal, &mut app);
    
    health_check_running.store(false, Ordering::Relaxed);

    let _ = handle.join();

    result
}

fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AppState,
) -> anyhow::Result<()> {
    let mut completed = false;
    let mut completion_timer = 0;
    const COMPLETION_DELAY: u32 = 3;
    
    loop {
        terminal.draw(|f| app.render(f))?;

        app.handle_events()?;

        if app.is_completed && !completed {
            completed = true;
            LogHelper::success(&app.event_sender, format!("任务已完成，{}秒后自动退出...", COMPLETION_DELAY));
        }
        
        if completed {
            completion_timer += 1;
            
            if completion_timer % 10 == 0 {
                let remaining = COMPLETION_DELAY - (completion_timer / 10);
                if remaining > 0 {
                    LogHelper::update_last_success(&app.event_sender, format!("任务已完成，{}秒后自动退出...", remaining));
                }
            }
            
            if completion_timer >= COMPLETION_DELAY * 10 {
                LogHelper::success(&app.event_sender, "正在退出程序...");
                break;
            }
        }

        if app.should_quit {
            break;
        }
        
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    Ok(())
}

fn get_system_info() -> SystemInfo {
    #[cfg(windows)]
    {
        use crate::windows_server::activation::ActivationManager;
        
        let mut info = SystemInfo::default();
        
        if let Ok(product_name) = ActivationManager::get_friendly_product_name() {
            info.product_name = product_name;
        }
        
        if let Ok(activation_info) = ActivationManager::get_activation_status() {
            info.activation_status = activation_info.format_status();
            info.is_activated = activation_info.is_activated();
            info.activation_type = activation_info.format_activation_type();
        }
        
        info
    }
    
    #[cfg(not(windows))]
    {
        SystemInfo::default()
    }
}
