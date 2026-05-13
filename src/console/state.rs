use super::event::{AppEvent, TaskInfo};
use super::send_event;
use crate::scheduler::TaskStatus;
use crate::utils::super_powershell::PowerShellStatus;
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use ratatui::{Frame, widgets::ScrollbarState};
use std::collections::VecDeque;
use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

const MAX_LOGS: usize = 100;

#[derive(Default)]
pub struct CommandStats {
    pub pending: usize,
    pub executed: usize,
}

pub struct AppState {
    pub logs: VecDeque<String>,
    pub progress: u16,
    pub progress_label: String,
    pub status: String,
    pub should_quit: bool,
    pub is_completed: bool,
    pub is_paused: bool,
    pub cancelled: Arc<AtomicBool>,
    pub pause_flag: Arc<AtomicBool>,
    pub powershell_status: PowerShellStatus,
    pub command_stats: CommandStats,
    pub log_scroll_state: ScrollbarState,
    pub log_scroll_offset: usize,
    pub auto_scroll: bool,
    pub event_receiver: Receiver<AppEvent>,
    pub event_sender: Sender<AppEvent>,
    pub tasks: HashMap<String, TaskInfo>,
    pub task_order: Vec<String>,
    pub current_task: Option<String>,
    pub system_info: SystemInfo,
}

#[derive(Clone, Debug)]
pub struct SystemInfo {
    pub product_name: String,
    pub activation_status: String,
    pub activation_type: String,
    pub is_activated: bool,
}

impl Default for SystemInfo {
    fn default() -> Self {
        Self {
            product_name: "检测中...".to_string(),
            activation_status: "检测中...".to_string(),
            activation_type: "".to_string(),
            is_activated: false,
        }
    }
}

impl AppState {
    pub fn new(event_receiver: Receiver<AppEvent>, event_sender: Sender<AppEvent>, system_info: SystemInfo) -> Self {
        Self {
            logs: VecDeque::with_capacity(MAX_LOGS),
            progress: 0,
            progress_label: String::from("准备中..."),
            status: String::from("正在初始化"),
            should_quit: false,
            is_completed: false,
            is_paused: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            pause_flag: Arc::new(AtomicBool::new(false)),
            powershell_status: PowerShellStatus::new(false),
            command_stats: CommandStats::default(),
            log_scroll_state: ScrollbarState::new(0),
            log_scroll_offset: 0,
            auto_scroll: true,
            event_receiver,
            event_sender,
            tasks: HashMap::new(),
            task_order: Vec::new(),
            current_task: None,
            system_info,
        }
    }

    pub fn handle_events(&mut self) -> io::Result<()> {
        self.handle_app_events()?;
        self.handle_keyboard_events()?;
        Ok(())
    }

    fn handle_app_events(&mut self) -> io::Result<()> {
        while let Ok(event) = self.event_receiver.try_recv() {
            match event {
                AppEvent::Log(msg) => {
                    self.add_log(msg);
                }
                AppEvent::UpdateLastLog(msg) => {
                    self.update_last_log(msg);
                }
                AppEvent::Progress(percent, label) => {
                    self.progress = percent;
                    self.progress_label = label;
                }
                AppEvent::Complete => {
                    self.status = String::from("完成");
                    self.progress = 100;
                    self.progress_label = String::from("全部完成！");
                    self.is_completed = true;
                }
                AppEvent::Error(msg) => {
                    self.status = format!("错误: {}", msg);
                    self.add_log(format!("[错误] {}", msg));
                }
                AppEvent::Cancel => {
                    self.cancelled.store(true, Ordering::Relaxed);
                    self.status = String::from("已取消");
                    self.add_log("[信息] 用户取消了操作".to_string());
                }
                AppEvent::Pause => {
                    self.is_paused = true;
                    self.pause_flag.store(true, Ordering::Relaxed);
                    self.status = String::from("已暂停");
                    self.add_log("[信息] 任务已暂停，按 P 键继续".to_string());
                }
                AppEvent::Resume => {
                    self.is_paused = false;
                    self.pause_flag.store(false, Ordering::Relaxed);
                    self.status = String::from("继续执行");
                    self.add_log("[信息] 任务继续执行".to_string());
                }
                AppEvent::PowerShellStatus {
                    is_alive,
                    is_available,
                    command_count,
                    persistent_mode,
                } => {
                    self.powershell_status = PowerShellStatus {
                        is_alive,
                        is_available,
                        command_count,
                        persistent_mode,
                    };
                }
                AppEvent::CommandStats { pending, executed } => {
                    self.command_stats.pending = pending;
                    self.command_stats.executed = executed;
                }
                AppEvent::TaskRegistered { id, name } => {
                    if !self.tasks.contains_key(&id) {
                        self.task_order.push(id.clone());
                    }
                    self.tasks.insert(id.clone(), TaskInfo {
                        id: id.clone(),
                        name,
                        status: TaskStatus::Pending,
                    });
                }
                AppEvent::TaskStatusUpdate { id, status } => {
                    if let Some(task) = self.tasks.get_mut(&id) {
                        task.status = status.clone();
                        if status == TaskStatus::Running {
                            self.current_task = Some(id.clone());
                            self.status = format!("执行: {}", task.name);
                        } else if status.is_terminal() {
                            if self.current_task.as_ref() == Some(&id) {
                                self.current_task = None;
                            }
                        }
                    }
                }
                AppEvent::TaskList(tasks) => {
                    self.task_order.clear();
                    for task in tasks {
                        self.task_order.push(task.id.clone());
                        self.tasks.insert(task.id.clone(), task);
                    }
                }
                AppEvent::UpdateSystemInfo(system_info) => {
                    self.system_info = system_info;
                }
            }
        }
        Ok(())
    }

    fn handle_keyboard_events(&mut self) -> io::Result<()> {
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => {
                        self.should_quit = true;
                    }
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        send_event(&self.event_sender, AppEvent::Cancel);
                    }
                    KeyCode::Char('p') => {
                        if self.is_paused {
                            send_event(&self.event_sender, AppEvent::Resume);
                        } else if !self.is_completed {
                            send_event(&self.event_sender, AppEvent::Pause);
                        }
                    }
                    KeyCode::Char('f') => {
                        self.auto_scroll = !self.auto_scroll;
                        if self.auto_scroll {
                            self.log_scroll_offset = self.logs.len().saturating_sub(1);
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.auto_scroll = false;
                        self.log_scroll_offset = self.log_scroll_offset.saturating_sub(1);
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        if self.log_scroll_offset < self.logs.len().saturating_sub(1) {
                            self.log_scroll_offset += 1;
                        }
                    }
                    KeyCode::PageUp => {
                        self.auto_scroll = false;
                        self.log_scroll_offset = self.log_scroll_offset.saturating_sub(10);
                    }
                    KeyCode::PageDown => {
                        if self.log_scroll_offset < self.logs.len().saturating_sub(1) {
                            self.log_scroll_offset = (self.log_scroll_offset + 10).min(self.logs.len().saturating_sub(1));
                        }
                    }
                    KeyCode::Home => {
                        self.auto_scroll = false;
                        self.log_scroll_offset = 0;
                    }
                    KeyCode::End => {
                        self.log_scroll_offset = self.logs.len().saturating_sub(1);
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn add_log(&mut self, msg: String) {
        if self.logs.len() >= MAX_LOGS {
            self.logs.pop_front();
            if self.log_scroll_offset > 0 {
                self.log_scroll_offset = self.log_scroll_offset.saturating_sub(1);
            }
        }
        self.logs.push_back(msg);
        
        if self.auto_scroll {
            self.log_scroll_offset = self.logs.len().saturating_sub(1);
        }
        
        self.log_scroll_state = self.log_scroll_state
            .content_length(self.logs.len())
            .position(self.log_scroll_offset);
    }

    fn update_last_log(&mut self, msg: String) {
        if let Some(last) = self.logs.back_mut() {
            *last = msg;
        } else {
            self.add_log(msg);
        }
    }

    pub fn render(&mut self, frame: &mut Frame) {
        super::render::render(self, frame);
    }
}
