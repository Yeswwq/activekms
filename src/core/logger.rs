use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Sender;
use tracing::{debug, error, info, trace, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warning,
    Error,
    Success,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Trace => "TRACE",
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warning => "WARN",
            LogLevel::Error => "ERROR",
            LogLevel::Success => "SUCCESS",
        }
    }

    pub fn prefix(&self) -> &'static str {
        match self {
            LogLevel::Trace => "[调试]",
            LogLevel::Debug => "[调试]",
            LogLevel::Info => "[信息]",
            LogLevel::Warning => "[警告]",
            LogLevel::Error => "[错误]",
            LogLevel::Success => "[成功]",
        }
    }

    pub fn to_tracing_level(&self) -> tracing::Level {
        match self {
            LogLevel::Trace => tracing::Level::TRACE,
            LogLevel::Debug => tracing::Level::DEBUG,
            LogLevel::Info => tracing::Level::INFO,
            LogLevel::Warning => tracing::Level::WARN,
            LogLevel::Error => tracing::Level::ERROR,
            LogLevel::Success => tracing::Level::INFO,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
    pub timestamp: DateTime<Utc>,
    pub target: Option<String>,
    pub task_id: Option<String>,
}

impl LogEntry {
    pub fn new(level: LogLevel, message: impl Into<String>) -> Self {
        Self {
            level,
            message: message.into(),
            timestamp: Utc::now(),
            target: None,
            task_id: None,
        }
    }

    pub fn with_target(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }

    pub fn with_task_id(mut self, task_id: impl Into<String>) -> Self {
        self.task_id = Some(task_id.into());
        self
    }

    pub fn format_message(&self) -> String {
        if let Some(task_id) = &self.task_id {
            format!("{} [{}] {}", self.level.prefix(), task_id, self.message)
        } else {
            format!("{} {}", self.level.prefix(), self.message)
        }
    }
}

use crate::console::AppEvent;

#[derive(Clone, Debug)]
pub struct Logger {
    event_sender: Option<Sender<AppEvent>>,
}

impl Logger {
    pub fn new(event_sender: Option<Sender<AppEvent>>) -> Self {
        Self { event_sender }
    }

    pub fn log(&self, entry: LogEntry) {
        match entry.level {
            LogLevel::Trace => trace!("{}", entry.message),
            LogLevel::Debug => debug!("{}", entry.message),
            LogLevel::Info => info!("{}", entry.message),
            LogLevel::Warning => warn!("{}", entry.message),
            LogLevel::Error => error!("{}", entry.message),
            LogLevel::Success => info!("[SUCCESS] {}", entry.message),
        }

        if let Some(sender) = &self.event_sender {
            let formatted_msg = entry.format_message();
            let _ = sender.send(AppEvent::Log(formatted_msg));
        }
    }

    pub fn trace(&self, message: impl Into<String>) {
        self.log(LogEntry::new(LogLevel::Trace, message));
    }

    pub fn debug(&self, message: impl Into<String>) {
        self.log(LogEntry::new(LogLevel::Debug, message));
    }

    pub fn info(&self, message: impl Into<String>) {
        self.log(LogEntry::new(LogLevel::Info, message));
    }

    pub fn warning(&self, message: impl Into<String>) {
        self.log(LogEntry::new(LogLevel::Warning, message));
    }

    pub fn error(&self, message: impl Into<String>) {
        self.log(LogEntry::new(LogLevel::Error, message));
    }

    pub fn success(&self, message: impl Into<String>) {
        self.log(LogEntry::new(LogLevel::Success, message));
    }

    pub fn with_task(&self, task_id: impl Into<String>) -> TaskLogger<'_> {
        TaskLogger {
            logger: self,
            task_id: task_id.into(),
        }
    }
}

pub struct TaskLogger<'a> {
    logger: &'a Logger,
    task_id: String,
}

impl<'a> TaskLogger<'a> {
    pub fn info(&self, message: impl Into<String>) {
        self.logger.log(
            LogEntry::new(LogLevel::Info, message).with_task_id(&self.task_id),
        );
    }

    pub fn debug(&self, message: impl Into<String>) {
        self.logger.log(
            LogEntry::new(LogLevel::Debug, message).with_task_id(&self.task_id),
        );
    }

    pub fn warning(&self, message: impl Into<String>) {
        self.logger.log(
            LogEntry::new(LogLevel::Warning, message).with_task_id(&self.task_id),
        );
    }

    pub fn error(&self, message: impl Into<String>) {
        self.logger.log(
            LogEntry::new(LogLevel::Error, message).with_task_id(&self.task_id),
        );
    }

    pub fn success(&self, message: impl Into<String>) {
        self.logger.log(
            LogEntry::new(LogLevel::Success, message).with_task_id(&self.task_id),
        );
    }
}

pub fn init_tracing() {
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .with_target(false)
        .with_thread_ids(false)
        .with_file(false)
        .with_line_number(false)
        .pretty()
        .finish();

    tracing::subscriber::set_global_default(subscriber)
        .expect("无法初始化 tracing subscriber");
}
