#[derive(Debug, Clone)]
pub struct PowerShellStatus {
    pub is_alive: bool,
    pub is_available: bool,
    pub command_count: u64,
    pub persistent_mode: bool,
}

impl std::fmt::Display for PowerShellStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "PowerShell 状态: {} | 模式: {} | 已执行命令数: {}",
            if self.is_alive { "运行中 ✓" } else { "已终止 ✗" },
            if self.persistent_mode { "持久会话" } else { "单次执行" },
            self.command_count
        )
    }
}

impl PowerShellStatus {
    pub fn new(is_available: bool) -> Self {
        Self {
            is_alive: false,
            is_available,
            command_count: 0,
            persistent_mode: false,
        }
    }
}
