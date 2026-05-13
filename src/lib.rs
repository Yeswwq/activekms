pub mod error;
pub mod utils;
pub mod windows_server;
pub mod console;
pub mod elevate;
pub mod zone;

pub mod core;
pub mod scheduler;
pub mod executor;
pub mod tasks;

pub use error::{ActiveKmsError, PowerShellError, WlanError, KmsError, PermissionError, AudioError, ActivationError, WinApiError, SchedulerError, TaskExecutionError, Result};
pub use utils::super_powershell::{
    PowerShellStatus,
    PowerShell, get_status as ps_get_status, is_available as ps_is_available,
    execute, execute_with_timeout,
};
pub use console::AppEvent;

pub use core::{Config, Logger, LogLevel};
pub use scheduler::{TaskScheduler, Task, TaskId, TaskPriority, TaskState, TaskStatus};
pub use executor::{Executor, ExecutorFactory, AsyncPowerShellExecutor, WinApiExecutor};
pub use tasks::{BusinessTask, create_default_tasks};
