use crate::error::PowerShellError;
use super::status::PowerShellStatus;
use crate::console::LogHelper;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ExecuteResult {
    #[allow(dead_code)]
    pub output: String,
    pub duration: Duration,
}

impl ExecuteResult {
    pub fn new(output: String, duration: Duration) -> Self {
        Self { output, duration }
    }
    
    pub fn format_duration(&self) -> String {
        let ms = self.duration.as_millis();
        format!("{}ms", ms)
    }
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[allow(dead_code)]
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

static INSTANCE: OnceLock<Arc<Mutex<PowerShell>>> = OnceLock::new();
static POWERSHELL_AVAILABLE: OnceLock<bool> = OnceLock::new();

fn check_availability() -> bool {
    *POWERSHELL_AVAILABLE.get_or_init(|| {
        #[cfg(windows)]
        {
            Command::new("powershell")
                .args(["-NoProfile", "-Command", "exit 0"])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
        #[cfg(not(windows))]
        {
            Command::new("powershell")
                .args(["-NoProfile", "-Command", "exit 0"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
    })
}

pub struct PowerShell {
    stdin: Arc<Mutex<ChildStdin>>,
    stdout_queue: Arc<Mutex<Vec<String>>>,
    stderr_queue: Arc<Mutex<Vec<String>>>,
    output_notify: Arc<Mutex<Receiver<()>>>,
    running: Arc<AtomicBool>,
    command_id: Arc<Mutex<u64>>,
    command_mutex: Arc<Mutex<()>>,
    available: bool,
    #[allow(clippy::type_complexity)]
    debug_callback: Option<Arc<Mutex<Box<dyn Fn(&str) + Send + Sync>>>>,
    _output_sender: Arc<Sender<()>>,
    _stdout_thread: JoinHandle<()>,
    _stderr_thread: JoinHandle<()>,
    _child: Mutex<Option<Child>>,
}

impl PowerShell {
    pub fn global() -> Arc<Mutex<Self>> {
        INSTANCE
            .get_or_init(|| {
                let powershell = Self::new().expect(
                    "PowerShell 初始化失败，请确保 PowerShell 已正确安装并可用"
                );
                Arc::new(Mutex::new(powershell))
            })
            .clone()
    }

    pub fn new() -> io::Result<Self> {
        let available = check_availability();
        if !available {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "PowerShell 不可用",
            ));
        }

        #[cfg(windows)]
        let mut child = {
            use std::os::windows::process::CommandExt;
            Command::new("powershell")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-NoLogo", "-NoExit"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()?
        };

        #[cfg(not(windows))]
        let mut child = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-NoLogo", "-NoExit"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let stdin = child.stdin.take().ok_or_else(|| {
            io::Error::new(io::ErrorKind::BrokenPipe, "无法获取 stdin")
        })?;

        let stdout = child.stdout.take().ok_or_else(|| {
            io::Error::new(io::ErrorKind::BrokenPipe, "无法获取 stdout")
        })?;

        let stderr = child.stderr.take().ok_or_else(|| {
            io::Error::new(io::ErrorKind::BrokenPipe, "无法获取 stderr")
        })?;

        let stdout_queue = Arc::new(Mutex::new(Vec::new()));
        let stderr_queue = Arc::new(Mutex::new(Vec::new()));
        let running = Arc::new(AtomicBool::new(true));
        let command_id = Arc::new(Mutex::new(0u64));
        let command_mutex = Arc::new(Mutex::new(()));
        
        let (output_sender, output_notify) = mpsc::channel();

        let stdout_queue_clone = Arc::clone(&stdout_queue);
        let running_clone = Arc::clone(&running);
        let sender_clone = output_sender.clone();
        let stdout_thread = thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                if !running_clone.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(line) = line {
                    if let Ok(mut queue) = stdout_queue_clone.lock() {
                        queue.push(line);
                    }
                    let _ = sender_clone.send(());
                }
            }
        });

        let stderr_queue_clone = Arc::clone(&stderr_queue);
        let running_clone = Arc::clone(&running);
        let sender_clone = output_sender.clone();
        let stderr_thread = thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines() {
                if !running_clone.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(line) = line {
                    if let Ok(mut queue) = stderr_queue_clone.lock() {
                        queue.push(line);
                    }
                    let _ = sender_clone.send(());
                }
            }
        });

        Ok(Self {
            stdin: Arc::new(Mutex::new(stdin)),
            stdout_queue,
            stderr_queue,
            output_notify: Arc::new(Mutex::new(output_notify)),
            running,
            command_id,
            command_mutex,
            available,
            debug_callback: None,
            _output_sender: Arc::new(output_sender),
            _stdout_thread: stdout_thread,
            _stderr_thread: stderr_thread,
            _child: Mutex::new(Some(child)),
        })
    }

    pub fn set_debug_callback<F>(&mut self, callback: F)
    where
        F: Fn(&str) + Send + Sync + 'static,
    {
        self.debug_callback = Some(Arc::new(Mutex::new(Box::new(callback))));
    }

    fn log_debug(&self, message: &str) {
        if LogHelper::is_debug_mode() {
            if let Some(callback) = &self.debug_callback {
                if let Ok(cb) = callback.lock() {
                    cb(message);
                }
            }
        }
    }

    pub fn is_available(&self) -> bool {
        self.available
    }

    pub fn is_alive(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn get_status(&self) -> PowerShellStatus {
        let command_count = match self.command_id.lock() {
            Ok(guard) => *guard,
            Err(_) => 0,
        };
        
        PowerShellStatus {
            is_alive: self.is_alive(),
            is_available: self.available,
            command_count,
            persistent_mode: true,
        }
    }

    #[allow(dead_code)]
    pub fn execute(&mut self, command: &str) -> Result<String, PowerShellError> {
        self.execute_with_timeout(command, DEFAULT_TIMEOUT).map(|r| r.output)
    }

    pub fn execute_with_timeout(
        &mut self,
        command: &str,
        timeout: Duration,
    ) -> Result<ExecuteResult, PowerShellError> {
        let (stdout, stderr, duration) = self.execute_raw(command, timeout)?;

        let errors: Vec<String> = stderr
            .iter()
            .filter(|line| {
                !line.contains("WARNING:")
                    && !line.contains("VERBOSE:")
                    && !line.contains("DEBUG:")
                    && !line.trim().is_empty()
            })
            .cloned()
            .collect();

        if !errors.is_empty() {
            return Err(PowerShellError::ExecutionError(errors.join("\n")));
        }

        Ok(ExecuteResult::new(stdout.join("\n"), duration))
    }

    fn execute_raw(
        &mut self,
        command: &str,
        timeout: Duration,
    ) -> Result<(Vec<String>, Vec<String>, Duration), PowerShellError> {
        if !self.is_alive() {
            return Err(PowerShellError::ProcessTerminated);
        }

        let _guard = self.command_mutex.lock().map_err(|_| {
            PowerShellError::LockFailed
        })?;

        self.clear_queues()?;

        {
            let mut cmd_id = self.command_id.lock().map_err(|_| {
                PowerShellError::LockFailed
            })?;
            *cmd_id += 1;
            let id = *cmd_id;
            self.log_debug(&format!("[PowerShell] 执行命令 #{}: {}", id, command));
        }

        let end_marker = format!("__END_{}__", Uuid::new_v4());
        let start_time = Instant::now();

        {
            let mut stdin = self.stdin.lock().map_err(|_| {
                PowerShellError::LockFailed
            })?;

            stdin.write_all(command.as_bytes())?;
            stdin.write_all(b"\n")?;
            stdin.write_all(format!("echo '{}'\n", end_marker).as_bytes())?;
            stdin.flush()?;
        }

        let result = self.wait_for_output(&end_marker, timeout, start_time);

        if result.is_err() {
            self.clear_queues()?;
        }

        result
    }

    fn wait_for_output(
        &self,
        end_marker: &str,
        timeout: Duration,
        start_time: Instant,
    ) -> Result<(Vec<String>, Vec<String>, Duration), PowerShellError> {
        let deadline = start_time + timeout;

        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(PowerShellError::Timeout(timeout));
            }

            let receiver = self.output_notify.lock().map_err(|_| {
                PowerShellError::LockFailed
            })?;

            match receiver.recv_timeout(remaining) {
                Ok(()) => {
                    drop(receiver);
                    
                    let stdout_queue = self.stdout_queue.lock().map_err(|_| {
                        PowerShellError::LockFailed
                    })?;
                    let stderr_queue = self.stderr_queue.lock().map_err(|_| {
                        PowerShellError::LockFailed
                    })?;

                    let has_end_marker =
                        stdout_queue.iter().any(|line| line == end_marker)
                            || stderr_queue.iter().any(|line| line == end_marker);

                    if has_end_marker {
                        let mut stdout_lines = Vec::new();
                        let mut stderr_lines = Vec::new();

                        for line in stdout_queue.iter() {
                            if line != end_marker
                                && !line.trim_start().starts_with("PS ")
                                && !line.is_empty()
                            {
                                stdout_lines.push(line.clone());
                            }
                        }

                        for line in stderr_queue.iter() {
                            if line != end_marker
                                && !line.trim_start().starts_with("PS ")
                                && !line.is_empty()
                            {
                                stderr_lines.push(line.clone());
                            }
                        }

                        drop(stdout_queue);
                        drop(stderr_queue);

                        self.clear_queues()?;

                        let elapsed = start_time.elapsed();
                        self.log_debug(&format!(
                            "[PowerShell] 命令完成，耗时: {:.2}s",
                            elapsed.as_secs_f64()
                        ));

                        return Ok((stdout_lines, stderr_lines, elapsed));
                    }
                    
                    drop(stdout_queue);
                    drop(stderr_queue);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    return Err(PowerShellError::Timeout(timeout));
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(PowerShellError::IoError(io::Error::new(
                        io::ErrorKind::BrokenPipe,
                        "输出通道已断开",
                    )));
                }
            }
        }
    }

    fn clear_queues(&self) -> Result<(), PowerShellError> {
        {
            let mut queue = self.stdout_queue.lock().map_err(|_| {
                PowerShellError::LockFailed
            })?;
            queue.clear();
        }
        {
            let mut queue = self.stderr_queue.lock().map_err(|_| {
                PowerShellError::LockFailed
            })?;
            queue.clear();
        }
        Ok(())
    }

    pub fn restart(&mut self) -> io::Result<()> {
        self.log_debug("[PowerShell] 正在重启进程...");

        self.running.store(false, Ordering::Relaxed);

        if let Ok(mut stdin) = self.stdin.lock() {
            let _ = stdin.write_all(b"exit\n");
            let _ = stdin.flush();
        }

        {
            if let Ok(mut child_opt) = self._child.lock() {
                if let Some(mut child) = child_opt.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }

        let debug_callback = self.debug_callback.clone();
        
        let new_instance = Self::new()?;
        
        *self = new_instance;
        
        self.debug_callback = debug_callback;

        self.log_debug("[PowerShell] 进程重启完成");
        Ok(())
    }

    #[allow(dead_code)]
    pub fn terminate(&mut self) -> Result<(), PowerShellError> {
        self.log_debug("[PowerShell] 正在终止进程...");
        
        self.running.store(false, Ordering::Relaxed);

        if let Ok(mut stdin) = self.stdin.lock() {
            let _ = stdin.write_all(b"exit\n");
            let _ = stdin.flush();
        }

        {
            if let Ok(mut child_opt) = self._child.lock() {
                if let Some(mut child) = child_opt.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
        
        self.log_debug("[PowerShell] 进程已终止");
        Ok(())
    }
}

impl Drop for PowerShell {
    fn drop(&mut self) {
        self.log_debug("[PowerShell] 正在关闭进程...");
        self.running.store(false, Ordering::Relaxed);

        if let Ok(mut stdin) = self.stdin.lock() {
            let _ = stdin.write_all(b"exit\n");
            let _ = stdin.flush();
        }

        if let Ok(mut child_opt) = self._child.lock() {
            if let Some(mut child) = child_opt.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }

        self.log_debug("[PowerShell] 进程已关闭");
    }
}

#[allow(dead_code)]
pub fn execute(command: &str) -> Result<String, PowerShellError> {
    let powershell = PowerShell::global();
    let mut ps = powershell.lock()
        .map_err(|_| PowerShellError::IoError(
            std::io::Error::other("PowerShell 锁定失败")
        ))?;
    ps.execute(command)
}

pub fn execute_with_timeout(
    command: &str,
    timeout: Duration,
) -> Result<ExecuteResult, PowerShellError> {
    let powershell = PowerShell::global();
    let mut ps = powershell.lock()
        .map_err(|_| PowerShellError::LockFailed)?;
    ps.execute_with_timeout(command, timeout)
}

#[allow(dead_code)]
pub fn terminate() -> Result<(), PowerShellError> {
    let powershell = PowerShell::global();
    let mut ps = powershell.lock()
        .map_err(|_| PowerShellError::LockFailed)?;
    ps.terminate()
}

pub fn get_status() -> PowerShellStatus {
    let powershell = PowerShell::global();
    let status = match powershell.lock() {
        Ok(ps) => ps.get_status(),
        Err(_) => PowerShellStatus::new(false),
    };
    status
}

pub fn is_available() -> bool {
    let powershell = PowerShell::global();
    let available = match powershell.lock() {
        Ok(ps) => ps.is_available(),
        Err(_) => false,
    };
    available
}

pub fn cleanup_global() {
    if let Some(instance) = INSTANCE.get() {
        if let Ok(mut ps) = instance.lock() {
            let _ = ps.terminate();
        }
    }
}

pub fn try_global() -> Result<Arc<Mutex<PowerShell>>, PowerShellError> {
    if !check_availability() {
        return Err(PowerShellError::NotAvailable);
    }
    
    let instance = PowerShell::global();
    {
        let ps = instance.lock().map_err(|_| {
            PowerShellError::LockFailed
        })?;
        
        if !ps.is_alive() {
            drop(ps);
            return Err(PowerShellError::ProcessTerminated);
        }
    }
    
    Ok(instance)
}
