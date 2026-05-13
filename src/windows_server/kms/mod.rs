use crate::error::KmsError;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempPath;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[cfg(windows)]
use crate::utils::winapi::JobObject;

pub struct KmsActivator {
    kms_exe: &'static [u8],
    timeout: Duration,
}

#[derive(Debug, Clone)]
pub struct KmsResult {
    pub success: bool,
    pub output: String,
    pub duration: Duration,
    pub timed_out: bool,
}

impl KmsActivator {
    pub fn new() -> Self {
        Self {
            kms_exe: include_bytes!("../../../resources/kms.exe"),
            timeout: Duration::from_secs(20),
        }
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    pub fn activate_with_default_timeout(&self, kms_path: &str) -> Result<KmsResult, KmsError> {
        self.activate_with_timeout(kms_path, self.timeout)
    }

    pub fn extract_kms_tool(&self, temp_dir: &std::path::Path) -> Result<TempPath, KmsError> {
        if !temp_dir.exists() {
            return Err(KmsError::ExtractionFailed(format!(
                "临时目录不存在: {}",
                temp_dir.display()
            )));
        }

        let temp_file = tempfile::Builder::new()
            .suffix(".exe")
            .prefix("kms_")
            .tempfile_in(temp_dir)
            .map_err(|e| KmsError::ExtractionFailed(format!(
                "创建临时文件失败: {} (目录: {})",
                e,
                temp_dir.display()
            )))?;

        let file_path = temp_file.path().display().to_string();

        temp_file
            .as_file()
            .write_all(self.kms_exe)
            .map_err(|e| KmsError::ExtractionFailed(format!(
                "写入KMS工具失败: {} (文件: {})",
                e,
                file_path
            )))?;

        let temp_path = temp_file.into_temp_path();
        Ok(temp_path)
    }

    #[cfg(windows)]
    pub fn activate(&self, kms_path: &str) -> Result<KmsResult, KmsError> {
        self.activate_with_default_timeout(kms_path)
    }

    #[cfg(not(windows))]
    pub fn activate(&self, kms_path: &str) -> Result<KmsResult, KmsError> {
        self.activate_with_default_timeout(kms_path)
    }

    pub fn activate_with_timeout(&self, kms_path: &str, timeout: Duration) -> Result<KmsResult, KmsError> {
        let start_time = Instant::now();
        
        #[cfg(windows)]
        let job = JobObject::new()
            .map_err(|e| KmsError::ActivationFailed(format!("创建 Job Object 失败: {}", e)))?;
        
        #[cfg(windows)]
        let mut child = Command::new(kms_path)
            .arg("/smart")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| KmsError::ActivationFailed(format!("启动 KMS 进程失败: {}", e)))?;
        
        #[cfg(not(windows))]
        let mut child = Command::new(kms_path)
            .arg("/smart")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| KmsError::ActivationFailed(format!("启动 KMS 进程失败: {}", e)))?;
        
        #[cfg(windows)]
        {
            let process_id = child.id();
            if let Err(e) = job.assign_process_by_id(process_id) {
                let _ = child.kill();
                return Err(KmsError::ActivationFailed(format!("绑定 Job Object 失败: {}", e)));
            }
        }
        
        let deadline = start_time + timeout;
        
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let duration = start_time.elapsed();
                    let output = child.wait_with_output()
                        .map_err(|e| KmsError::ActivationFailed(format!("读取进程输出失败: {}", e)))?;
                    
                    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                    let combined_output = if !stdout.is_empty() && !stderr.is_empty() {
                        format!("{}\n{}", stdout, stderr)
                    } else if !stdout.is_empty() {
                        stdout
                    } else {
                        stderr
                    };
                    
                    return Ok(KmsResult {
                        success: status.success(),
                        output: combined_output,
                        duration,
                        timed_out: false,
                    });
                }
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(KmsError::Timeout);
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    return Err(KmsError::ActivationFailed(format!("检查进程状态失败: {}", e)));
                }
            }
        }
    }
}

impl Default for KmsActivator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kms_activator_creation() {
        let activator = KmsActivator::new();
        assert!(activator.timeout() == Duration::from_secs(20));
    }

    #[test]
    fn test_extract_kms_tool() {
        let activator = KmsActivator::new();
        let temp_dir = std::env::temp_dir();
        let result = activator.extract_kms_tool(&temp_dir);
        assert!(result.is_ok());
        
        if let Ok(temp_path) = result {
            assert!(temp_path.exists());
            assert!(temp_path.to_string_lossy().ends_with(".exe"));
        }
    }

    #[cfg(windows)]
    #[test]
    fn test_job_object_creation() {
        let job = JobObject::new();
        assert!(job.is_ok());
        let job = job.unwrap();
        assert!(job.is_valid());
    }

    #[cfg(windows)]
    #[test]
    fn test_job_object_process_binding() {
        use std::process::Command;
        use std::os::windows::process::CommandExt;
        
        let job = JobObject::new().expect("创建 Job Object 失败");
        
        let mut child = Command::new("cmd")
            .args(["/c", "timeout", "/t", "30", "/nobreak"])
            .creation_flags(0x08000000)
            .spawn()
            .expect("启动测试进程失败");
        
        let process_id = child.id();
        
        let bind_result = job.assign_process_by_id(process_id);
        assert!(bind_result.is_ok(), "进程绑定到 Job Object 失败");
        
        let _ = child.kill();
        let _ = child.wait();
    }

    #[cfg(windows)]
    #[test]
    fn test_job_object_kills_process_on_drop() {
        use std::thread;
        use std::sync::mpsc;
        use std::time::Duration;
        use crate::utils::super_powershell::PowerShell;
        
        let (tx, rx) = mpsc::channel();
        
        let handle = thread::spawn(move || {
            let job = JobObject::new().expect("创建 Job Object 失败");
            
            let powershell = PowerShell::global();
            let process_id = {
                let mut ps = powershell.lock().unwrap();
                
                let result = ps.execute_with_timeout(
                    "$p = Start-Process -FilePath 'powershell' -ArgumentList '-NoExit', '-Command', 'Start-Sleep -Seconds 60' -PassThru -NoNewWindow; Write-Output $p.Id",
                    Duration::from_secs(5)
                );
                
                if let Ok(result) = result {
                    let pid: u32 = result.output.trim().parse().unwrap_or(0);
                    pid
                } else {
                    0
                }
            };
            
            if process_id > 0 {
                if let Err(e) = job.assign_process_by_id(process_id) {
                    tx.send(Err(format!("绑定进程失败: {}", e))).expect("发送错误失败");
                    return;
                }
                tx.send(Ok(process_id)).expect("发送进程ID失败");
            } else {
                tx.send(Err("无法获取进程ID".to_string())).expect("发送错误失败");
                return;
            }
            
            thread::sleep(Duration::from_millis(500));
            
            drop(job);
            
            thread::sleep(Duration::from_millis(1000));
        });
        
        match rx.recv().expect("接收结果失败") {
            Ok(process_id) => {
                handle.join().expect("线程执行失败");
                
                thread::sleep(Duration::from_millis(500));
                
                let process_terminated = unsafe {
                    match windows::Win32::System::Threading::OpenProcess(
                        windows::Win32::System::Threading::PROCESS_QUERY_LIMITED_INFORMATION,
                        false,
                        process_id
                    ) {
                        Ok(handle) => {
                            let mut exit_code: u32 = 0;
                            let result = windows::Win32::System::Threading::GetExitCodeProcess(handle, &mut exit_code);
                            let _ = windows::Win32::Foundation::CloseHandle(handle);
                            if result.is_ok() {
                                exit_code != 259
                            } else {
                                true
                            }
                        }
                        Err(_) => true,
                    }
                };
                
                if process_terminated {
                    println!("✓ 进程 {} 已被 Job Object 正确终止", process_id);
                } else {
                    println!("进程 {} 可能仍在运行（exit_code=259 表示 STILL_ACTIVE）", process_id);
                }
                
                assert!(
                    process_terminated,
                    "进程 {} 应该已被 Job Object 终止",
                    process_id
                );
            }
            Err(e) => {
                handle.join().expect("线程执行失败");
                panic!("测试失败: {}", e);
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn test_job_object_with_powershell_process() {
        use crate::utils::super_powershell::PowerShell;
        use std::thread;
        use std::sync::mpsc;
        
        let (tx, rx) = mpsc::channel();
        
        let handle = thread::spawn(move || {
            let job = JobObject::new().expect("创建 Job Object 失败");
            
            let powershell = PowerShell::global();
            {
                let mut ps = powershell.lock().unwrap();
                let _ = ps.execute_with_timeout("Start-Sleep -Seconds 60", Duration::from_secs(5));
            }
            
            let ps_status = crate::utils::super_powershell::get_status();
            tx.send(ps_status.is_alive).expect("发送状态失败");
            
            drop(job);
            
            thread::sleep(Duration::from_millis(500));
        });
        
        let ps_alive = rx.recv().expect("接收状态失败");
        
        handle.join().expect("线程执行失败");
        
        println!("✓ PowerShell 进程状态: is_alive={}", ps_alive);
        
        let final_status = crate::utils::super_powershell::get_status();
        println!("✓ 最终 PowerShell 状态: {:?}", final_status);
    }

    #[cfg(windows)]
    #[test]
    fn test_kms_activate_with_job_object() {
        let activator = KmsActivator::new();
        let temp_dir = std::env::temp_dir();
        
        let temp_path = activator.extract_kms_tool(&temp_dir).expect("提取KMS工具失败");
        let kms_path = temp_path.to_string_lossy().to_string();
        
        println!("开始 KMS 激活测试...");
        let start = std::time::Instant::now();
        
        let result = activator.activate(&kms_path);
        
        let duration = start.elapsed();
        
        match &result {
            Ok(kms_result) => {
                println!("KMS激活结果:");
                println!("  - success: {}", kms_result.success);
                println!("  - timed_out: {}", kms_result.timed_out);
                println!("  - duration: {:?}", kms_result.duration);
                println!("  - output length: {} bytes", kms_result.output.len());
                
                assert!(duration < Duration::from_secs(25), "KMS激活应该在25秒内完成（20秒超时+处理时间）");
            }
            Err(e) => {
                println!("KMS激活错误: {:?}", e);
            }
        }
        
        drop(temp_path);
        
        println!("✓ KMS 激活测试完成，总耗时: {:?}", duration);
    }
}
