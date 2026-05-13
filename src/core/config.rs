use serde::{Deserialize, Serialize};
use std::time::Duration;
use crate::{ActiveKmsError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub scheduler: SchedulerConfig,
    pub powershell: PowerShellConfig,
    pub logging: LoggingConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            scheduler: SchedulerConfig::default(),
            powershell: PowerShellConfig::default(),
            logging: LoggingConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchedulerConfig {
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
        }
    }
}

impl Config {
    pub fn from_file(path: &str) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| ActiveKmsError::Config(format!("读取配置文件失败: {}", e)))?;
        
        let config: Config = toml::from_str(&content)
            .map_err(|e| ActiveKmsError::Config(format!("解析配置文件失败: {}", e)))?;
        
        Ok(config)
    }

    pub fn save_to_file(&self, path: &str) -> Result<()> {
        let content = toml::to_string_pretty(self)
            .map_err(|e| ActiveKmsError::Config(format!("序列化配置失败: {}", e)))?;
        
        std::fs::write(path, content)
            .map_err(|e| ActiveKmsError::Config(format!("写入配置文件失败: {}", e)))?;
        
        Ok(())
    }
}
