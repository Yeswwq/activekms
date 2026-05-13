use crate::{ActiveKmsError, Config, Logger, Result, PowerShellError};
use crate::executor::Executor;
use crate::scheduler::task::Task;
use async_trait::async_trait;
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct PowerShellConfig {
    pub persistent_mode: bool,
    pub command_timeout: Duration,
    pub restart_on_failure: bool,
    pub max_restart_attempts: u8,
}

impl Default for PowerShellConfig {
    fn default() -> Self {
        Self {
            persistent_mode: true,
            command_timeout: Duration::from_secs(60),
            restart_on_failure: true,
            max_restart_attempts: 3,
        }
    }
}

pub struct AsyncPowerShellExecutor {
    config: PowerShellConfig,
    logger: Logger,
    powershell: Arc<Mutex<Option<crate::utils::super_powershell::PowerShell>>>,
}

impl AsyncPowerShellExecutor {
    pub fn new(config: PowerShellConfig, logger: Logger) -> Self {
        Self {
            config,
            logger,
            powershell: Arc::new(Mutex::new(None)),
        }
    }

    pub fn from_config(config: &Config, logger: Logger) -> Self {
        Self::new(
            PowerShellConfig {
                persistent_mode: config.powershell.persistent_mode,
                command_timeout: config.powershell.command_timeout,
                restart_on_failure: config.powershell.restart_on_failure,
                max_restart_attempts: config.powershell.max_restart_attempts,
            },
            logger,
        )
    }

    fn ensure_initialized(&self) -> Result<()> {
        let mut ps = self.powershell.lock();
        
        if ps.is_none() {
            let new_ps = crate::utils::super_powershell::PowerShell::new()
                .map_err(|e| PowerShellError::InitializationFailed(e.to_string()))?;
            *ps = Some(new_ps);
        }
        
        Ok(())
    }

    async fn execute_command(&self, command: &str, timeout_duration: Duration) -> Result<String> {
        self.ensure_initialized()?;
        
        let ps = self.powershell.clone();
        let command = command.to_string();
        
        let result = tokio::task::spawn_blocking(move || {
            let mut ps_guard = ps.lock();
            if let Some(ref mut ps) = *ps_guard {
                ps.execute_with_timeout(&command, timeout_duration)
                    .map(|r| r.output)
                    .map_err(|e| ActiveKmsError::PowerShell(e))
            } else {
                Err(ActiveKmsError::PowerShell(PowerShellError::ProcessTerminated))
            }
        })
        .await
        .map_err(|e| ActiveKmsError::Other(format!("任务执行异常: {}", e)))??;
        
        Ok(result)
    }

    pub async fn execute_script(&self, script: &str) -> Result<String> {
        self.execute_command(script, self.config.command_timeout).await
    }

    pub async fn execute_with_timeout(&self, script: &str, timeout_duration: Duration) -> Result<String> {
        self.execute_command(script, timeout_duration).await
    }

    pub fn is_available(&self) -> bool {
        let ps = self.powershell.lock();
        ps.as_ref().map(|p| p.is_available()).unwrap_or(false)
    }

    pub fn is_alive(&self) -> bool {
        let ps = self.powershell.lock();
        ps.as_ref().map(|p| p.is_alive()).unwrap_or(false)
    }

    pub fn restart(&self) -> Result<()> {
        let mut ps = self.powershell.lock();
        
        if let Some(ref mut ps) = *ps {
            ps.restart()
                .map_err(|e| PowerShellError::InitializationFailed(e.to_string()))?;
        }
        
        Ok(())
    }

    pub fn restart_with_retry(&self, max_attempts: u8) -> Result<()> {
        for attempt in 1..=max_attempts {
            if self.restart().is_ok() && self.is_alive() {
                return Ok(());
            }
            if attempt < max_attempts {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
        Err(PowerShellError::InitializationFailed("重启失败，已达最大重试次数".to_string()).into())
    }
}

#[async_trait]
impl Executor for AsyncPowerShellExecutor {
    async fn execute(&self, task: &Task) -> Result<()> {
        let task_logger = self.logger.with_task(&task.id);
        
        if !self.is_available() {
            task_logger.error("PowerShell 不可用");
            return Err(ActiveKmsError::PowerShell(PowerShellError::NotAvailable));
        }

        if !self.is_alive() {
            if self.config.restart_on_failure {
                task_logger.warning(format!("PowerShell 进程已终止，正在重启（最多{}次）...", self.config.max_restart_attempts));
                self.restart_with_retry(self.config.max_restart_attempts)?;
                task_logger.success("PowerShell 进程已重启");
            } else {
                task_logger.error("PowerShell 进程已终止");
                return Err(ActiveKmsError::PowerShell(PowerShellError::ProcessTerminated));
            }
        }

        Ok(())
    }

    fn name(&self) -> &str {
        "PowerShell"
    }

    fn requires_powershell(&self) -> bool {
        true
    }
}
