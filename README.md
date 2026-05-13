# ActiveKMS

<div align="center">

![Rust](https://img.shields.io/badge/Rust-1.70+-orange.svg)
![Platform](https://img.shields.io/badge/Platform-Windows-blue.svg)
![License](https://img.shields.io/badge/License-MIT-green.svg)

**Windows 智能激活工具 - 基于 Rust 的高性能 KMS 激活解决方案**

[功能特点](#功能特点) • [架构设计](#架构设计) • [快速开始](#快速开始) • [开发指南](#开发指南)

</div>

---

## 📖 项目简介

ActiveKMS 是一个使用 Rust 编写的 Windows KMS 激活工具，采用现代化的终端用户界面（TUI），提供智能化的系统激活体验。项目核心特点是实现了 PowerShell 进程复用技术，显著提升了命令执行效率。

## ✨ 功能特点

### 🚀 核心优势

- **PowerShell 进程复用** - 所有命令在同一 PowerShell 进程中执行，避免重复启动开销
- **持久化会话管理** - 环境变量和会话状态在命令间保持，支持复杂工作流
- **高性能执行** - 相比传统方式性能提升 95%+，命令执行时间从秒级降至毫秒级
- **现代化 TUI 界面** - 基于 Ratatui 的美观终端界面，实时显示执行进度和状态

### 🔧 功能模块

1. **WiFi 连接控制**
   - 自动检测网络类型（有线/无线/无网络）
   - TCP 连通性检测（ping 重试机制）
   - 信号强度优先的连接策略
   - 主备 WiFi 配置 + 智能切换
   - 连接后网络连通性验证

2. **KMS 智能激活**
   - 自动提取内嵌 KMS 工具
   - 智能激活 Windows 系统
   - 激活状态查询（WinAPI）

3. **电源方案优化**
   - 配置所有电源方案（平衡、节能、高性能）
   - 关闭显示器、磁盘、睡眠超时
   - 禁用系统休眠功能

4. **系统清理**
   - 清理非即插即用设备（PnP）
   - 系统事件日志清理
   - 临时文件清理与回收站清空
   - WiFi 配置文件清理

5. **音频设备管理**
   - 音频设备枚举
   - 声道测试
   - 设备状态检测

6. **权限管理**
   - 自动检测管理员权限
   - 智能提权处理（ShellExecuteExW）
   - UAC 兼容

7. **360安全中心管理**
   - 检测360安全中心安装状态
   - 自动启用被禁用的启动项

## 🏗️ 架构设计

### 整体架构

```
┌──────────────────────────────────────────────────────────────────┐
│                       ActiveKMS 应用                              │
├──────────────────────────────────────────────────────────────────┤
│  ┌────────────────────────────────────────────────────────────┐  │
│  │              Console Layer (TUI 界面层)                     │  │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────┐  │  │
│  │  │  Render  │  │  State   │  │  Event   │  │LogHelper │  │  │
│  │  └──────────┘  └──────────┘  └──────────┘  └──────────┘  │  │
│  │                    ↕ mpsc Channel                          │  │
│  │  ┌──────────────────────────────────────────────────────┐ │  │
│  │  │                  EventBus (事件总线)                  │ │  │
│  │  └──────────────────────────────────────────────────────┘ │  │
│  └────────────────────────────────────────────────────────────┘  │
│                              ↓                                   │
│  ┌────────────────────────────────────────────────────────────┐  │
│  │           Scheduler Layer (任务调度层)                      │  │
│  │  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐    │  │
│  │  │TaskScheduler │  │DependencyMgr │  │StateManager  │    │  │
│  │  │  (调度器)    │→ │ (依赖管理)   │→ │ (状态管理)   │    │  │
│  │  └──────────────┘  └──────────────┘  └──────────────┘    │  │
│  │         ↓                                                  │  │
│  │  ┌──────────────────────────────────────────────────────┐ │  │
│  │  │            Tokio Async Runtime (异步运行时)           │ │  │
│  │  └──────────────────────────────────────────────────────┘ │  │
│  └────────────────────────────────────────────────────────────┘  │
│                              ↓                                   │
│  ┌────────────────────────────────────────────────────────────┐  │
│  │           Executor Layer (执行器层)                         │  │
│  │  ┌────────────────────┐  ┌──────────────────────────┐    │  │
│  │  │ ExecutorFactory    │  │ Executor Trait (策略)     │    │  │
│  │  │  (工厂模式)        │→ │                          │    │  │
│  │  └────────────────────┘  └──────────────────────────┘    │  │
│  │           ↓                           ↓                    │  │
│  │  ┌────────────────────┐  ┌──────────────────────────┐    │  │
│  │  │AsyncPowerShellExec │  │    WinApiExecutor        │    │  │
│  │  │ (异步PS执行器)     │  │    (WinAPI执行器)        │    │  │
│  │  └────────────────────┘  └──────────────────────────┘    │  │
│  └────────────────────────────────────────────────────────────┘  │
│                              ↓                                   │
│  ┌────────────────────────────────────────────────────────────┐  │
│  │        Super PowerShell Layer (进程复用核心层)              │  │
│  │  ┌──────────────────────────────────────────────────────┐ │  │
│  │  │    PowerShell (全局单例)                              │ │  │
│  │  │    ├─ 持久化 PowerShell 子进程                        │ │  │
│  │  │    ├─ stdin/stdout/stderr 流管理                      │ │  │
│  │  │    ├─ 命令计数器 + 超时控制                           │ │  │
│  │  │    └─ 自动重启 + 健康检查                             │ │  │
│  │  └──────────────────────────────────────────────────────┘ │  │
│  └────────────────────────────────────────────────────────────┘  │
│                              ↓                                   │
│  ┌────────────────────────────────────────────────────────────┐  │
│  │         Windows Server Layer (Windows 服务层)               │  │
│  │  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐    │  │
│  │  │   WLAN   │ │   KMS    │ │  Power   │ │  Audio   │    │  │
│  │  └──────────┘ └──────────┘ └──────────┘ └──────────┘    │  │
│  │  ┌──────────┐ ┌──────────┐                               │  │
│  │  │Activation│ │ Cleaner  │                               │  │
│  │  └──────────┘ └──────────┘                               │  │
│  └────────────────────────────────────────────────────────────┘  │
│                              ↓                                   │
│  ┌────────────────────────────────────────────────────────────┐  │
│  │              Core Layer (核心基础层)                        │  │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────────────────┐    │  │
│  │  │  Config  │  │  Logger  │  │ Error (thiserror)    │    │  │
│  │  │(TOML配置)│  │(tracing) │  │ (分层错误类型)       │    │  │
│  │  └──────────┘  └──────────┘  └──────────────────────┘    │  │
│  └────────────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────────────┘
```

### 核心设计模式

#### 1. PowerShell 进程复用机制

项目采用全局单例模式管理 PowerShell 进程，实现进程级别的复用：

```rust
// 全局单例 PowerShell 实例 (OnceLock 线程安全懒初始化)
pub struct PowerShell {
    stdin: Arc<Mutex<ChildStdin>>,
    stdout_queue: Arc<Mutex<Vec<String>>>,
    stderr_queue: Arc<Mutex<Vec<String>>>,
    running: Arc<AtomicBool>,
    command_id: Arc<Mutex<u64>>,
    command_mutex: Arc<Mutex<()>>,
    _child: Mutex<Option<Child>>,
    // ...
}
static INSTANCE: OnceLock<Arc<Mutex<PowerShell>>> = OnceLock::new();

impl PowerShell {
    pub fn global() -> Arc<Mutex<Self>> {
        INSTANCE.get_or_init(|| {
            Arc::new(Mutex::new(Self::new().expect("PowerShell 不可用")))
        }).clone()
    }
}
```

**优势：**
- 避免重复启动 PowerShell 进程的开销
- 环境变量在命令间保持
- 支持复杂的多步骤工作流
- 性能提升 95%+

#### 2. 任务调度器模式 (Scheduler Pattern)

基于 Tokio 异步运行时的任务调度系统：

```rust
pub struct TaskScheduler {
    business_tasks: Arc<DashMap<TaskId, Box<dyn BusinessTask>>>,
    state_manager: Arc<TaskStateManager>,
    dependency_manager: Arc<RwLock<DependencyManager>>,
    executor_factory: Arc<ExecutorFactory>,
    // ...
}
```

**核心能力：**
- **依赖解析**: 基于拓扑排序(Topological Sort)自动计算任务执行顺序
- **循环依赖检测**: 注册时自动检测并拒绝循环依赖
- **状态机管理**: 任务状态(Pending→Running→Success/Failed/Skipped)严格流转
- **暂停/恢复**: 通过 `AtomicBool` 标志实现运行时暂停控制
- **批量重试**: 每个任务独立配置重试次数和延迟

#### 3. 策略模式 + 工厂模式 (Executor Layer)

执行器层采用策略模式，通过 Trait 定义执行接口，工厂模式创建具体执行器：

```rust
#[async_trait]
pub trait Executor: Send + Sync {
    async fn execute(&self, task: &Task) -> Result<()>;
    fn name(&self) -> &str;
    fn is_available(&self) -> bool;
    fn requires_powershell(&self) -> bool;
}

pub enum ExecutorType {
    PowerShell,  // 异步 PowerShell 执行器
    WinApi,      // 原生 Windows API 执行器
}
```

**可扩展的两种执行器：**
- `AsyncPowerShellExecutor`: 基于 spawn_blocking 将同步 PowerShell 调用桥接到 Tokio 异步生态
- `WinApiExecutor`: 直接调用 Windows API，无需 PowerShell 进程

#### 4. 事件驱动架构 (Event-Driven)

任务层与 UI 层通过 `mpsc::channel` + `EventBus` 实现松耦合通信：

```rust
pub enum AppEvent {
    Log(String),
    Progress(u16, String),
    TaskStatusUpdate { id: String, status: TaskStatus },
    TaskRegistered { id: String, name: String },
    Complete,
    Pause,
    // ...
}
```

- 任务执行进度实时推送到 TUI 界面
- 支持暂停/恢复控制
- 日志分级输出（Debug/Info/Warning/Error/Success，核心层通过 tracing 额外支持 Trace）

#### 5. 分层错误处理

使用 `thiserror` 构建层次化错误类型体系：

```rust
pub enum ActiveKmsError {
    PowerShell(PowerShellError),
    Wlan(WlanError),
    Kms(KmsError),
    Scheduler(SchedulerError),
    TaskExecution(TaskExecutionError),
    Skipped(String),
    DependencyNotMet(String),
    // ...
}
```

每种子系统拥有独立的错误枚举，支持精确的错误分类和处理（如 `is_skipped()` 判断任务是否应跳过）。

### 模块职责

| 模块 | 职责 | 关键文件 |
|------|------|---------|
| **console** | TUI 界面渲染、事件处理、状态管理 | `runner.rs`, `render.rs`, `event.rs`, `state.rs`, `event_bus.rs`, `log_helper.rs` |
| **scheduler** | 任务调度、依赖解析(拓扑排序)、状态机 | `mod.rs`, `task.rs`, `state.rs`, `dependency.rs`, `state_manager.rs`, `context.rs` |
| **executor** | 执行器抽象(Trait)、工厂模式、异步桥接 | `mod.rs`, `powershell.rs`, `winapi.rs`, `factory.rs` |
| **tasks** | 业务任务实现(BusinessTask trait) | `mod.rs`, `network.rs`, `wifi_connect.rs`, `wifi.rs`, `kms.rs`, `power.rs`, `audio.rs`, `cleanup.rs`, `device_cleanup.rs` |
| **core** | 配置管理(TOML)、日志系统(tracing + 双通道) | `config.rs`, `logger.rs` |
| **utils::super_powershell** | PowerShell 进程管理核心(全局单例) | `mod.rs`, `executor.rs`, `status.rs` |
| **utils::winapi** | Windows API 工具封装(进程管理、事件日志、作业对象) | `mod.rs`, `process.rs`, `event_log.rs`, `job_object.rs` |
| **utils::qihoo360** | 360安全卫士启动项管理 | (单文件模块) |
| **windows_server::wlan** | WiFi 连接控制、网络类型检测、连通性测试、缓存管理 | `mod.rs`, `handle.rs`, `config.rs`, `connect.rs`, `scan.rs`, `manager.rs`, `status.rs`, `tcp_check.rs` |
| **windows_server::kms** | KMS 激活服务交互 | `mod.rs` |
| **windows_server::activation** | Windows 激活状态查询(WinAPI) | `mod.rs` |
| **windows_server::power** | 电源方案配置、休眠管理 | `mod.rs` |
| **windows_server::audio** | 音频设备枚举、声道测试 | `mod.rs`, `handle.rs`, `device.rs`, `playback.rs` |
| **windows_server::system_cleaner** | 系统清理(非即插即用设备、临时文件等) | `system_cleaner.rs` |

## 🛠️ 技术栈

### 核心依赖

| 依赖 | 版本 | 用途 |
|------|------|------|
| **tokio** | 1.40 | 异步运行时，驱动任务调度 |
| **ratatui** | 0.29 | 终端用户界面(TUI) |
| **crossterm** | 0.28 | 跨平台终端控制 |
| **anyhow** | 1.0 | 通用错误上下文 |
| **thiserror** | 1.0 | 分层错误类型派生 |
| **tracing** | 0.1 | 结构化日志框架 |
| **tracing-subscriber** | 0.3 | 日志订阅者(支持 env-filter) |
| **serde / serde_json** | 1.0 | 序列化/反序列化 |
| **toml** | 0.8 | TOML 配置文件解析 |
| **parking_lot** | 0.12 | 高性能同步原语(替代 std::sync) |
| **dashmap** | 6.0 | 并发 HashMap |
| **tempfile** | 3.20 | 临时文件管理 |
| **chrono** | 0.4 | 时间处理(含 serde 支持) |
| **async-trait** | 0.1 | 异步 Trait 支持 |
| **scopeguard** | 1.2 | RAII 资源清理 |
| **self-replace** | 1.5 | 程序自删除 |
| **uuid** | 1.0 | 唯一标识符生成 |
| **regex** | 1.10 | 正则表达式 |
| **lazy_static** | 1.5 | 懒初始化静态变量 |
| **com-policy-config** | 0.6 | COM 线程策略配置 |

### Windows API 功能

```toml
[target.'cfg(windows)'.dependencies]
windows = { version = "0.61", features = [
    "Win32_Foundation",
    "Win32_Security",
    "Win32_System_Threading",
    "Win32_System_Registry",
    "Win32_System_Console",
    "Win32_System_LibraryLoader",
    "Win32_System_Environment",
    "Win32_System_EventLog",
    "Win32_System_Power",
    "Win32_System_Memory",
    "Win32_System_SystemServices",
    "Win32_System_JobObjects",
    "Win32_UI_Shell",
    "Win32_UI_Shell_PropertiesSystem",
    "Win32_UI_WindowsAndMessaging",
    "Win32_Storage_FileSystem",
    "Win32_Storage_StructuredStorage",
    "Win32_Devices_DeviceAndDriverInstallation",
    "Win32_NetworkManagement_WiFi",
    "Win32_NetworkManagement_Ndis",
    "Win32_NetworkManagement_IpHelper",
    "Win32_Networking_WinSock",
    "Win32_System_IO",
    "Win32_System_Com",
    "Win32_Media_Audio",
    "Win32_Media",
    "Win32_System_Com_StructuredStorage",
    "Win32_System_Variant",
    "Win32_System_Diagnostics_Etw",
] }
```

## 🚀 快速开始

### 系统要求

- Windows 10/11
- 管理员权限
- Rust 1.70+ (仅开发时需要)

### 使用方法

#### 方式一：直接运行（推荐）

```powershell
# 双击运行 start.cmd 或在 PowerShell 中执行
.\start.cmd
```

#### 方式二：从源码构建

```powershell
# 克隆仓库
git clone <repository-url>
cd activekms

# 构建发布版本
cargo build --release

# 运行
.\target\release\activekms.exe
```

### 执行流程

```
程序启动
  ↓
TUI 初始化 (Ratatui + Crossterm)
  ↓
检测管理员权限 → [不足] → 提权重启 (ShellExecuteExW "runas")
  ↓
初始化 PowerShell 全局单例 (创建持久化进程)
  ↓
创建 Tokio 异步运行时
  ↓
初始化 TaskScheduler (Config + Logger + ExecutorFactory)
  ↓
注册任务并验证依赖 (拓扑排序 + 循环检测)
  ├── NetworkCheckTask  → 网络类型检测 + 连通性测试
  ├── WifiConnectTask   → [依赖: network_check] WiFi 连接
  ├── KmsTask           → KMS 激活
  ├── PowerTask         → 电源方案配置
  ├── DeviceCleanupTask → 设备清理
  ├── AudioTask         → 音频设备检测
  ├── SystemCleanupTask → 系统清理
  └── WifiCleanupTask   → WiFi 配置清理
  ↓
按拓扑顺序异步执行所有任务
  ├── 实时事件推送 → TUI 界面更新
  ├── 支持暂停/恢复
  └── 单任务重试机制
  ↓
清理资源 (close PowerShell + defer cleanup_global)
  ↓
360安全中心启动项检查与修复
  ↓
程序自删除 (self-replace)
  ↓
TUI 退出 (3秒倒计时)
```

### WiFi 配置

在 `start.cmd` 中配置 WiFi 信息：

```batch
:: 主WiFi配置
set wifi1=YourWiFiName
set password1=YourWiFiPassword

:: 备用WiFi配置
set wifi2=BackupWiFiName
set password2=BackupWiFiPassword
```

**WiFi 连接逻辑：**
1. 检测网络类型（有线/无线/无网络）
2. 检测网络连通性（TCP 连通性检测，重试3次间隔2秒）
3. 如果网络已连通 → 跳过 WiFi 连接
4. 如果网络不通：
   - 信号强度优先策略：扫描可用网络，优先连接信号最强的配置 WiFi
   - 信号优先失败 → 逐次尝试每个配置的 WiFi
   - 每次连接后验证网络连通性
   - 所有 WiFi 都失败 → 继续执行后续任务（不阻塞）

## 📊 性能数据

### PowerShell 进程复用效果

| 指标 | 传统方式 | 进程复用 | 提升 |
|------|---------|---------|------|
| 首次命令执行 | 0.35s | 0.35s | - |
| 后续命令执行 | 0.35s | 0.01s | **97%** |
| 10次命令总耗时 | 3.5s | 0.45s | **87%** |
| 环境变量持久化 | ❌ | ✅ | - |

### 内存占用

- 程序本体: ~2MB
- PowerShell 进程: ~30MB
- 总内存占用: ~35MB

## 🔧 开发指南

### 项目结构

```
activekms/
├── src/
│   ├── main.rs              # 程序入口(TUI启动+任务调度+自删除)
│   ├── lib.rs               # 库模块导出
│   ├── error.rs             # 分层错误类型定义(thiserror)
│   ├── elevate.rs           # 管理员权限检测与提权
│   ├── zone.rs              # Zone.Identifier 移除
│   ├── core/                # 核心基础层
│   │   ├── mod.rs
│   │   ├── config.rs        # TOML 配置管理(scheduler/PS/logging)
│   │   └── logger.rs        # tracing + EventBus 双通道日志
│   ├── console/             # TUI 界面层
│   │   ├── mod.rs
│   │   ├── event.rs         # AppEvent 事件定义
│   │   ├── state.rs         # TUI 状态管理
│   │   ├── render.rs        # Ratatui 界面渲染
│   │   ├── runner.rs        # 事件循环+TUI启动器
│   │   ├── event_bus.rs     # 事件总线(封装mpsc)
│   │   └── log_helper.rs    # 日志快捷发送工具
│   ├── scheduler/           # 任务调度层
│   │   ├── mod.rs           # TaskScheduler 核心
│   │   ├── task.rs          # Task 元数据定义
│   │   ├── state.rs         # TaskState + TaskStatus 状态机
│   │   ├── dependency.rs    # 依赖管理(拓扑排序+循环检测)
│   │   ├── state_manager.rs # DashMap 驱动的状态管理器
│   │   └── context.rs       # TaskExecutionContext 执行上下文
│   ├── executor/            # 执行器层
│   │   ├── mod.rs           # Executor Trait 定义
│   │   ├── powershell.rs    # AsyncPowerShellExecutor(spawn_blocking桥接)
│   │   ├── winapi.rs        # WinApiExecutor(原生API)
│   │   └── factory.rs       # ExecutorFactory + ExecutorType
│   ├── tasks/               # 业务任务实现
│   │   ├── mod.rs           # BusinessTask trait + create_default_tasks
│   │   ├── network.rs       # 网络类型检测+连通性测试
│   │   ├── wifi_connect.rs  # WiFi 连接(信号优先+逐次重试)
│   │   ├── wifi.rs          # WiFi 配置清理任务
│   │   ├── kms.rs           # KMS 激活任务
│   │   ├── power.rs         # 电源方案配置任务
│   │   ├── audio.rs         # 音频设备检测任务
│   │   ├── cleanup.rs       # 系统清理任务
│   │   └── device_cleanup.rs # 设备清理任务
│   ├── utils/               # 工具层
│   │   ├── mod.rs
│   │   ├── super_powershell/ # PowerShell 核心
│   │   │   ├── mod.rs        # 全局单例+测试套件
│   │   │   ├── executor.rs   # PowerShell 进程管理
│   │   │   └── status.rs     # 状态报告
│   │   ├── winapi/           # Windows API 封装
│   │   │   ├── mod.rs
│   │   │   ├── process.rs    # 进程管理
│   │   │   ├── event_log.rs  # 事件日志
│   │   │   └── job_object.rs # 作业对象
│   │   └── qihoo360.rs       # 360安全中心管理
│   └── windows_server/       # Windows 服务层
│       ├── mod.rs
│       ├── kms/              # KMS 激活模块
│       ├── power/            # 电源管理模块
│       ├── audio/            # 音频管理模块
│       │   ├── mod.rs
│       │   ├── handle.rs     # 音频句柄
│       │   ├── device.rs     # 设备管理
│       │   ├── playback.rs   # 播放控制
│       │   └── test.rs       # 音频测试
│       ├── wlan/             # WiFi/网络模块
│       │   ├── mod.rs
│       │   ├── handle.rs     # WLAN句柄
│       │   ├── connect.rs    # WiFi连接
│       │   ├── scan.rs       # WiFi扫描
│       │   ├── manager.rs    # 连接管理器
│       │   ├── profile.rs    # WiFi配置文件
│       │   ├── status.rs     # 连接状态+网络类型检测
│       │   ├── tcp_check.rs  # TCP连通性检测
│       │   ├── cache.rs      # WiFi缓存
│       │   ├── notification.rs # WiFi通知
│       │   └── ...
│       ├── activation/       # 激活状态查询
│       └── system_cleaner.rs # 系统清理
├── tests/                    # 集成测试(作为 examples 注册)
│   ├── test_wifi_connection.rs
│   ├── test_audio_complete.rs
│   ├── test_power_verification.rs
│   ├── test_system_cleanup.rs
│   ├── test_activation_status.rs
│   └── ...
├── resources/
│   └── kms.exe              # KMS 工具
├── start.cmd                # 启动脚本(含WiFi配置)
├── Cargo.toml               # 项目配置
└── README.md
```

### 扩展开发

#### 添加新业务任务

1. 在 `src/tasks/` 创建新任务文件，实现 `BusinessTask` trait：

```rust
use async_trait::async_trait;
use crate::Result;
use crate::scheduler::task::{Task, TaskId, TaskPriority};
use crate::scheduler::context::TaskExecutionContext;
use crate::tasks::BusinessTask;

pub struct MyNewTask {
    id: TaskId,
    name: String,
}

impl MyNewTask {
    pub fn new() -> Self {
        Self {
            id: "my_new_task".to_string(),
            name: "我的新任务".to_string(),
        }
    }
}

#[async_trait]
impl BusinessTask for MyNewTask {
    fn id(&self) -> &TaskId {
        &self.id
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn priority(&self) -> TaskPriority {
        TaskPriority::normal()
    }

    fn dependencies(&self) -> Vec<TaskId> {
        vec![] // 或 vec!["other_task".to_string()]
    }

    // 可选: 指定执行器类型，默认 ExecutorType::PowerShell
    fn executor_type(&self) -> ExecutorType {
        ExecutorType::PowerShell
    }

    async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
        context.log_info("开始执行新任务...");

        // 通过定义 executor_type() 指定 PowerShell 执行器即可
        // 业务逻辑通过 super_powershell 模块的便捷函数调用
        use crate::utils::super_powershell::execute;
        let output = execute("Write-Output 'Hello'")?;
        context.log_info(format!("输出: {}", output));

        context.log_success("新任务完成");
        Ok(())
    }

    // 可选: 自定义元数据（超时、重试等）
    fn to_task(&self) -> Task {
        Task::new(self.id().clone(), self.name())
            .with_priority(self.priority())
            .with_dependencies(self.dependencies())
            .with_timeout(Duration::from_secs(30))
            .with_retry(3, Duration::from_secs(2))
    }
}
```

2. 在 `src/tasks/mod.rs` 中注册：

```rust
pub fn create_default_tasks() -> Vec<Box<dyn BusinessTask>> {
    vec![
        Box::new(KmsTask::new()),
        Box::new(PowerTask::new()),
        Box::new(MyNewTask::new()),  // 添加新任务
        // ...
    ]
}
```

#### 任务依赖配置

通过 `dependencies()` 方法声明任务间依赖关系：

```rust
fn dependencies(&self) -> Vec<TaskId> {
    vec!["network_check".to_string(), "wifi_connect".to_string()]
}
```

- 调度器使用**拓扑排序**自动确定执行顺序
- 注册时自动检测**循环依赖**并拒绝
- 依赖不存在的任务会**立即报错**

#### 使用执行上下文

`TaskExecutionContext` 提供了丰富的工具方法：

```rust
async fn execute(&self, context: &TaskExecutionContext) -> Result<()> {
    // 日志输出（自动关联任务ID）
    context.log_info("处理中...");
    context.log_warning("警告信息");
    context.log_error("错误信息");
    context.log_success("操作成功");

    // 更新任务状态
    context.update_status(TaskStatus::Running).await;
    context.update_progress(50, Some("处理中...".to_string())).await;

    // 发送 UI 事件
    context.send_event(AppEvent::Progress(50, "处理中...".to_string()));

    // 获取 event_sender（用于需要原始 Sender 的场景）
    if let Some(sender) = context.event_sender() {
        LogHelper::send_log(sender, LogLevel::Info, "自定义日志");
    }

    Ok(())
}
```

#### 使用 PowerShell 管理器

```rust
use crate::utils::super_powershell::{execute, execute_with_timeout, get_status};

// 简单执行（使用全局单例 PowerShell 进程）
let output = execute("Write-Output 'Hello World'")?;

// 带超时执行
let result = execute_with_timeout(
    "Get-Process",
    Duration::from_secs(10)
)?;

// 查询 PowerShell 状态
let status = get_status();
println!("命令计数: {}", status.command_count);

// 设置环境变量（在持久化会话中保持）
execute("$env:MY_VAR = 'value'")?;
let value = execute("Write-Output $env:MY_VAR")?; // 可以读取
```

### 运行测试

```powershell
# 运行库单元测试
cargo test --lib -- --nocapture

# 运行特定模块测试
cargo test --lib scheduler:: -- --nocapture

# 运行集成测试(examples)
cargo run --example test_wifi_connection
cargo run --example test_audio_complete
cargo run --example test_power_verification
cargo run --example test_activation_status

# 运行代码质量检查
cargo clippy --all-targets
```

## 📝 开发维护注意事项

### 架构约束

1. **异步运行时依赖**
   - 项目使用 Tokio 作为异步运行时，`TaskScheduler::execute_all()` 必须在 Tokio 上下文中调用
   - `main.rs` 中通过 `rt.block_on()` 创建运行时并阻塞等待完成
   - 同步任务应通过 `tokio::task::spawn_blocking()` 桥接到异步生态

2. **PowerShell 进程生命周期**
   - 全局 PowerShell 单例在首次调用时初始化，程序退出前通过 `cleanup_global()` 清理
   - `scopeguard::defer!` 确保异常退出时也能正确清理
   - panic hook 中也会调用 `cleanup_global()` 防止僵尸进程

3. **事件通道管理**
   - `mpsc::channel` 的 `Sender` 被多处克隆持有（任务线程、日志系统等）
   - 所有 `Sender` 必须被 drop 后，TUI 事件循环才能正常退出
   - `TaskScheduler::execute_all()` 内部通过 `drop(tx)` 通知 worker 任务发送完毕

### 任务开发检查清单

添加新任务时，确保完成以下步骤：

- [ ] 在 `src/tasks/` 创建任务文件，实现 `BusinessTask` trait
- [ ] 正确定义 `id()`（唯一标识）、`dependencies()`（依赖关系）
- [ ] 在 `create_default_tasks()` 中注册
- [ ] 如需自定义超时/重试，重写 `to_task()` 方法
- [ ] 添加 `Skipped` 错误处理（网络不通时跳过而非报错）
- [ ] 在 `Console Layer` 中注册对应的事件处理（如需自定义 UI 展示）
- [ ] 编写集成测试（`tests/` 目录下创建 example）

### 错误处理规范

```rust
// 任务应跳过的场景：使用 ActiveKmsError::Skipped
if wifi_skip_flag.load(Ordering::Relaxed) {
    return Err(ActiveKmsError::Skipped("网络已连通".to_string()));
}

// 可恢复的错误：依赖调度器的重试机制
// 在 to_task() 中设置 max_retries 和 retry_delay

// 不可恢复的错误：直接返回错误
Err(ActiveKmsError::Other("无法初始化".to_string()))
```

`Skipped` 和 `Failed` 的区别：
- `Skipped`: 逻辑上合理的跳过（如已有网络则跳过 WiFi 连接），不计入失败
- `Failed`: 执行异常或无法完成，计入失败统计

### 线程安全注意事项

| 组件 | 同步原语 | 说明 |
|------|---------|------|
| PowerShell 全局实例 | `Arc<Mutex<PowerShell>>` | 全局单例，跨线程共享 |
| 任务注册表 | `Arc<DashMap<TaskId, Box<dyn BusinessTask>>>` | 高并发读写的 HashMap |
| 依赖管理器 | `Arc<RwLock<DependencyManager>>` | 读多写少场景 |
| 状态管理器 | `DashMap<TaskId, TaskState>` | 高频状态更新 |
| 暂停标志 | `Arc<AtomicBool>` | 跨线程同步控制 |

### 测试策略

项目采用**双层测试架构**：

1. **单元测试** (`#[cfg(test)] mod tests`)
   - 位于各模块源码文件中
   - 测试 PowerShell 进程复用、调度器逻辑、依赖解析等
   - 运行: `cargo test --lib`

2. **集成测试** (`tests/` 目录，注册为 Cargo examples)
   - 完整流程测试（WiFi 连接、音频检测、电源配置等）
   - 需要 Windows 环境和管理员权限
   - 运行: `cargo run --example test_xxx`

### 常见问题

**Q: 为什么使用 `dashmap` 而不是标准 `HashMap`？**
A: 任务调度涉及多线程并发访问（状态更新、任务查询），`DashMap` 提供更细粒度的锁，比 `Arc<RwLock<HashMap>>` 性能更好。

**Q: PowerShell 进程挂死怎么办？**
A: `AsyncPowerShellExecutor` 内置 `restart_with_retry()` 机制，配置 `restart_on_failure: true` 和 `max_restart_attempts: 3`，会在检测到进程终止时自动重启。

**Q: 如何添加新的执行器类型？**
A: 实现 `Executor` trait，在 `ExecutorFactory` 中添加工厂方法，在 `ExecutorType` 枚举中添加新变体。

**Q: 为什么集成测试用 `[[example]]` 而非 `[[test]]`？**
A: 集成测试需要 Windows 管理员权限和完整的系统环境，作为 examples 运行可以避免 `cargo test` 时自动执行导致失败。每个测试独立编译运行。

## 🤝 贡献指南

欢迎贡献代码！请遵循以下步骤：

1. Fork 本仓库
2. 创建特性分支 (`git checkout -b feature/AmazingFeature`)
3. 提交更改 (`git commit -m 'Add some AmazingFeature'`)
4. 推送到分支 (`git push origin feature/AmazingFeature`)
5. 创建 Pull Request

### 代码规范

- 遵循 Rust 标准命名规范
- 添加必要的注释和文档
- 编写单元测试
- 运行 `cargo clippy` 检查代码质量

## 📄 许可证

本项目采用 MIT 许可证 - 详见 [LICENSE](LICENSE) 文件

## 🙏 致谢

- [Ratatui](https://github.com/ratatui-org/ratatui) - 优秀的 TUI 框架
- [Windows-rs](https://github.com/microsoft/windows-rs) - Windows API 绑定
- Rust 社区的所有贡献者

## 📮 联系方式

如有问题或建议，请提交 Issue 或 Pull Request。

---

<div align="center">

**⭐ 如果这个项目对你有帮助，请给一个 Star！⭐**

Made with ❤️ by Rust

</div>
