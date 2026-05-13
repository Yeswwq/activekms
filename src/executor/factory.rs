use crate::{Config, Logger};
use crate::executor::{AsyncPowerShellExecutor, WinApiExecutor, Executor};
use std::sync::Arc;

#[derive(Clone)]
pub struct ExecutorFactory {
    config: Config,
    logger: Logger,
}

impl ExecutorFactory {
    pub fn new(config: Config, logger: Logger) -> Self {
        Self { config, logger }
    }

    pub fn create_powershell_executor(&self) -> Arc<AsyncPowerShellExecutor> {
        Arc::new(AsyncPowerShellExecutor::from_config(&self.config, self.logger.clone()))
    }

    pub fn create_winapi_executor(&self) -> Arc<WinApiExecutor> {
        Arc::new(WinApiExecutor::from_config(&self.config, self.logger.clone()))
    }

    pub fn create_executor(&self, executor_type: ExecutorType) -> Arc<dyn Executor> {
        match executor_type {
            ExecutorType::PowerShell => self.create_powershell_executor(),
            ExecutorType::WinApi => self.create_winapi_executor(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutorType {
    PowerShell,
    WinApi,
}
