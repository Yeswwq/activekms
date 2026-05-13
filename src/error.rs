use std::io;
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ActiveKmsError {
    #[error("PowerShell 错误: {0}")]
    PowerShell(#[from] PowerShellError),
    
    #[error("WLAN 错误: {0}")]
    Wlan(#[from] WlanError),
    
    #[error("KMS 激活错误: {0}")]
    Kms(#[from] KmsError),
    
    #[error("权限错误: {0}")]
    Permission(#[from] PermissionError),
    
    #[error("音频错误: {0}")]
    Audio(#[from] AudioError),
    
    #[error("激活状态错误: {0}")]
    Activation(#[from] ActivationError),
    
    #[error("Windows API 错误: {0}")]
    WinApi(#[from] WinApiError),
    
    #[error("任务调度错误: {0}")]
    Scheduler(#[from] SchedulerError),
    
    #[error("任务执行错误: {0}")]
    TaskExecution(#[from] TaskExecutionError),
    
    #[error("IO 错误: {0}")]
    Io(#[from] io::Error),
    
    #[error("配置错误: {0}")]
    Config(String),
    
    #[error("序列化错误: {0}")]
    Serialization(#[from] serde_json::Error),
    
    #[error("任务取消")]
    Cancelled,
    
    #[error("任务超时")]
    Timeout,
    
    #[error("任务跳过: {0}")]
    Skipped(String),
    
    #[error("依赖未满足: {0}")]
    DependencyNotMet(String),
    
    #[error("{0}")]
    Other(String),
}

impl From<String> for ActiveKmsError {
    fn from(msg: String) -> Self {
        ActiveKmsError::Other(msg)
    }
}

impl From<&str> for ActiveKmsError {
    fn from(msg: &str) -> Self {
        ActiveKmsError::Other(msg.to_string())
    }
}

impl ActiveKmsError {
    pub fn is_skipped(&self) -> bool {
        matches!(self, ActiveKmsError::Skipped(_))
    }
    
    pub fn skipped_reason(&self) -> Option<&str> {
        match self {
            ActiveKmsError::Skipped(reason) => Some(reason),
            _ => None,
        }
    }
}

#[derive(Debug, Error)]
pub enum PowerShellError {
    #[error("命令执行超时: {0:?}")]
    Timeout(Duration),
    
    #[error("IO 错误: {0}")]
    IoError(#[from] io::Error),
    
    #[error("执行错误: {0}")]
    ExecutionError(String),
    
    #[error("PowerShell 不可用")]
    NotAvailable,
    
    #[error("PowerShell 进程已终止")]
    ProcessTerminated,
    
    #[error("PowerShell 锁定失败")]
    LockFailed,
    
    #[error("PowerShell 输出解析失败: {0}")]
    ParseError(String),
    
    #[error("PowerShell 初始化失败: {0}")]
    InitializationFailed(String),
}

impl PowerShellError {
    pub fn is_timeout(&self) -> bool {
        matches!(self, PowerShellError::Timeout(_))
    }

    pub fn is_not_available(&self) -> bool {
        matches!(self, PowerShellError::NotAvailable)
    }
}

#[derive(Debug, Error)]
pub enum WlanError {
    #[error("WLAN 错误 (代码: {code}): {message}")]
    ApiError { code: u32, message: String },
    
    #[error("无效的 SSID: {0}")]
    InvalidSsid(String),
    
    #[error("无效的密码长度")]
    InvalidPasswordLength,
    
    #[error("连接超时")]
    ConnectionTimeout,
    
    #[error("断开连接超时")]
    DisconnectionTimeout,
    
    #[error("扫描网络失败: {0}")]
    ScanFailed(String),
    
    #[error("获取接口失败: {0}")]
    InterfaceFailed(String),
}

impl WlanError {
    pub fn new(code: u32, message: impl Into<String>) -> Self {
        WlanError::ApiError {
            code,
            message: message.into(),
        }
    }
    
    pub fn with_reason(code: u32, message: impl Into<String>, reason_code: Option<u32>) -> Self {
        let base_msg = message.into();
        let full_msg = if let Some(rc) = reason_code {
            if rc != 0 {
                format!("{} (原因代码: 0x{:08X})", base_msg, rc)
            } else {
                base_msg
            }
        } else {
            base_msg
        };
        WlanError::ApiError {
            code,
            message: full_msg,
        }
    }
}

#[derive(Debug, Error)]
pub enum KmsError {
    #[error("KMS 工具提取失败: {0}")]
    ExtractionFailed(String),
    
    #[error("KMS 激活失败: {0}")]
    ActivationFailed(String),
    
    #[error("KMS 工具执行超时")]
    Timeout,
}

#[derive(Debug, Error)]
pub enum PermissionError {
    #[error("需要管理员权限")]
    RequiresElevation,
    
    #[error("权限请求失败: {0}")]
    ElevationFailed(String),
    
    #[error("无法获取当前程序路径: {0}")]
    PathError(String),
}

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("音频API错误 (代码: {code}): {message}")]
    ApiError { code: u32, message: String },
    
    #[error("COM初始化失败: {0}")]
    ComInitFailed(String),
    
    #[error("未找到音频设备")]
    NoAudioDevices,
    
    #[error("设备枚举失败: {0}")]
    EnumerationFailed(String),
    
    #[error("音频格式不支持: {0}")]
    FormatNotSupported(String),
    
    #[error("音频播放失败: {0}")]
    PlaybackFailed(String),
    
    #[error("声道测试失败: {0}")]
    ChannelTestFailed(String),
}

impl AudioError {
    pub fn new(code: u32, message: impl Into<String>) -> Self {
        AudioError::ApiError {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Error)]
pub enum ActivationError {
    #[error("Windows API 调用失败 (函数: {api_name}, 错误码: 0x{error_code:08X})")]
    ApiCallFailed { api_name: String, error_code: u32 },
    
    #[error("注册表访问失败 (路径: {path}): {reason}")]
    RegistryAccessFailed { path: String, reason: String },
    
    #[error("无法加载 DLL: {0}")]
    DllLoadFailed(String),
    
    #[error("无法获取函数地址: {0}")]
    FunctionNotFound(String),
    
    #[error("无效的数据格式: {field} - {reason}")]
    InvalidData { field: String, reason: String },
    
    #[error("SKU ID 列表为空")]
    EmptySkuList,
    
    #[error("产品密钥信息缺失")]
    MissingProductKey,
    
    #[error("激活状态未知: {0}")]
    UnknownStatus(String),
}

impl ActivationError {
    pub fn api_failed(api_name: impl Into<String>, error_code: u32) -> Self {
        ActivationError::ApiCallFailed {
            api_name: api_name.into(),
            error_code,
        }
    }
    
    pub fn registry_failed(path: impl Into<String>, reason: impl Into<String>) -> Self {
        ActivationError::RegistryAccessFailed {
            path: path.into(),
            reason: reason.into(),
        }
    }
    
    pub fn invalid_data(field: impl Into<String>, reason: impl Into<String>) -> Self {
        ActivationError::InvalidData {
            field: field.into(),
            reason: reason.into(),
        }
    }
}

#[derive(Debug, Error)]
pub enum WinApiError {
    #[error("Windows API 调用失败: {0}")]
    ApiCallFailed(String),

    #[error("无效的句柄")]
    InvalidHandle,

    #[error("权限不足")]
    InsufficientPrivileges,

    #[error("资源未找到: {0}")]
    NotFound(String),

    #[error("操作不支持")]
    NotSupported,
}

#[derive(Debug, Error)]
pub enum SchedulerError {
    #[error("任务不存在: {0}")]
    TaskNotFound(String),

    #[error("检测到循环依赖")]
    CircularDependency,

    #[error("任务已存在: {0}")]
    TaskAlreadyExists(String),

    #[error("调度器未初始化")]
    NotInitialized,

    #[error("调度器已关闭")]
    Shutdown,

    #[error("无效的任务状态转换: {0} -> {1}")]
    InvalidStateTransition(String, String),

    #[error("缺少依赖任务: 任务 '{task_id}' 需要以下依赖 [{missing_deps}]")]
    MissingDependencies {
        task_id: String,
        missing_deps: String,
    },
}

#[derive(Debug, Error)]
pub enum TaskExecutionError {
    #[error("任务执行失败: {0}")]
    ExecutionFailed(String),

    #[error("任务重试次数超限: {0}")]
    MaxRetriesExceeded(u8),

    #[error("任务依赖失败: {0}")]
    DependencyFailed(String),

    #[error("任务被取消")]
    Cancelled,

    #[error("任务超时")]
    Timeout,
}

pub type Result<T> = std::result::Result<T, ActiveKmsError>;
