use crate::scheduler::TaskStatus;
use super::state::SystemInfo;

#[derive(Debug, Clone)]
pub struct TaskInfo {
    pub id: String,
    pub name: String,
    pub status: TaskStatus,
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    Log(String),
    UpdateLastLog(String),
    Progress(u16, String),
    Complete,
    Error(String),
    Cancel,
    Pause,
    Resume,
    PowerShellStatus {
        is_alive: bool,
        is_available: bool,
        command_count: u64,
        persistent_mode: bool,
    },
    CommandStats {
        pending: usize,
        executed: usize,
    },
    TaskRegistered {
        id: String,
        name: String,
    },
    TaskStatusUpdate {
        id: String,
        status: TaskStatus,
    },
    TaskList(Vec<TaskInfo>),
    UpdateSystemInfo(SystemInfo),
}
