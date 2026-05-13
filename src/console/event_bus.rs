use super::event::AppEvent;
use super::log_helper::{LogHelper, LogLevel};
use std::sync::mpsc::Sender;

#[derive(Clone)]
pub struct EventBus {
    sender: Sender<AppEvent>,
}

impl EventBus {
    pub fn new(sender: Sender<AppEvent>) -> Self {
        Self { sender }
    }

    pub fn send(&self, event: AppEvent) -> Result<(), String> {
        self.sender.send(event)
            .map_err(|e| format!("事件发送失败: {}", e))
    }

    pub fn send_log(&self, level: LogLevel, message: impl Into<String>) {
        LogHelper::send_log(&self.sender, level, message);
    }

    pub fn info(&self, message: impl Into<String>) {
        LogHelper::info(&self.sender, message);
    }

    pub fn success(&self, message: impl Into<String>) {
        LogHelper::success(&self.sender, message);
    }

    pub fn warning(&self, message: impl Into<String>) {
        LogHelper::warning(&self.sender, message);
    }

    pub fn error(&self, message: impl Into<String>) {
        LogHelper::error(&self.sender, message);
    }

    pub fn debug(&self, message: impl Into<String>) {
        LogHelper::debug(&self.sender, message);
    }

    pub fn send_progress(&self, percent: u16, label: impl Into<String>) {
        LogHelper::send_progress(&self.sender, percent, label);
    }

    pub fn send_error(&self, error: impl std::fmt::Display) {
        LogHelper::send_error(&self.sender, error);
    }

    pub fn update_last_log(&self, level: LogLevel, message: impl Into<String>) {
        LogHelper::update_last_log(&self.sender, level, message);
    }

    pub fn update_last_info(&self, message: impl Into<String>) {
        LogHelper::update_last_info(&self.sender, message);
    }

    pub fn update_last_success(&self, message: impl Into<String>) {
        LogHelper::update_last_success(&self.sender, message);
    }

    pub fn sender(&self) -> &Sender<AppEvent> {
        &self.sender
    }
}

pub fn send_event(sender: &Sender<AppEvent>, event: AppEvent) {
    if let Err(e) = sender.send(event) {
        eprintln!("[错误] 事件发送失败: {}", e);
    }
}
