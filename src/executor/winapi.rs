use crate::{Config, Logger, Result};
use crate::executor::Executor;
use crate::scheduler::task::Task;
use async_trait::async_trait;

pub struct WinApiExecutor {
    logger: Logger,
}

impl WinApiExecutor {
    pub fn new(logger: Logger) -> Self {
        Self { logger }
    }

    pub fn from_config(_config: &Config, logger: Logger) -> Self {
        Self::new(logger)
    }
}

#[async_trait]
impl Executor for WinApiExecutor {
    async fn execute(&self, task: &Task) -> Result<()> {
        let task_logger = self.logger.with_task(&task.id);
        task_logger.info(format!("使用 WinAPI 执行任务: {}", task.name));
        Ok(())
    }

    fn name(&self) -> &str {
        "WinAPI"
    }

    fn requires_powershell(&self) -> bool {
        false
    }
}
