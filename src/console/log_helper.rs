use std::sync::mpsc::Sender;
use super::event::AppEvent;
use super::send_event;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Success,
    Warning,
    Error,
    Debug,
}

impl LogLevel {
    pub fn prefix(&self) -> &'static str {
        match self {
            LogLevel::Info => "[信息]",
            LogLevel::Success => "[成功]",
            LogLevel::Warning => "[警告]",
            LogLevel::Error => "[错误]",
            LogLevel::Debug => "[调试]",
        }
    }

    pub fn is_important(&self) -> bool {
        matches!(self, LogLevel::Success | LogLevel::Error | LogLevel::Warning)
    }
}

static DEBUG_MODE: OnceLock<bool> = OnceLock::new();

pub struct LogHelper;

impl LogHelper {
    pub fn is_debug_mode() -> bool {
        *DEBUG_MODE.get_or_init(|| {
            std::env::var("debug")
                .map(|v| v.to_lowercase() == "on")
                .unwrap_or(false)
        })
    }

    pub fn send_log(sender: &Sender<AppEvent>, level: LogLevel, message: impl Into<String>) {
        if level == LogLevel::Debug && !Self::is_debug_mode() {
            return;
        }

        let formatted_msg = format!("{} {}", level.prefix(), message.into());
        send_event(sender, AppEvent::Log(formatted_msg));
    }

    pub fn info(sender: &Sender<AppEvent>, message: impl Into<String>) {
        Self::send_log(sender, LogLevel::Info, message);
    }

    pub fn success(sender: &Sender<AppEvent>, message: impl Into<String>) {
        Self::send_log(sender, LogLevel::Success, message);
    }

    pub fn warning(sender: &Sender<AppEvent>, message: impl Into<String>) {
        Self::send_log(sender, LogLevel::Warning, message);
    }

    pub fn error(sender: &Sender<AppEvent>, message: impl Into<String>) {
        Self::send_log(sender, LogLevel::Error, message);
    }

    pub fn debug(sender: &Sender<AppEvent>, message: impl Into<String>) {
        Self::send_log(sender, LogLevel::Debug, message);
    }

    pub fn update_last_log(sender: &Sender<AppEvent>, level: LogLevel, message: impl Into<String>) {
        if level == LogLevel::Debug && !Self::is_debug_mode() {
            return;
        }

        let formatted_msg = format!("{} {}", level.prefix(), message.into());
        send_event(sender, AppEvent::UpdateLastLog(formatted_msg));
    }

    pub fn update_last_info(sender: &Sender<AppEvent>, message: impl Into<String>) {
        Self::update_last_log(sender, LogLevel::Info, message);
    }

    pub fn update_last_success(sender: &Sender<AppEvent>, message: impl Into<String>) {
        Self::update_last_log(sender, LogLevel::Success, message);
    }

    pub fn send_error(sender: &Sender<AppEvent>, error: impl std::fmt::Display) {
        send_event(sender, AppEvent::Error(error.to_string()));
    }

    pub fn send_progress(sender: &Sender<AppEvent>, percent: u16, label: impl Into<String>) {
        send_event(sender, AppEvent::Progress(percent, label.into()));
    }
}
