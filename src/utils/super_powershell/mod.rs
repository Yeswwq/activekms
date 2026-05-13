mod executor;
mod status;

pub use crate::error::PowerShellError;
pub use executor::{ExecuteResult, PowerShell, execute_with_timeout, get_status, is_available, cleanup_global, try_global};
#[allow(unused_imports)]
pub use executor::execute;
pub use status::PowerShellStatus;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_executor_availability() {
        let powershell = PowerShell::global();
        assert!(powershell.lock().unwrap().is_available());
    }

    #[test]
    fn test_executor_execute_with_output() {
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();
        let output = ps.execute("Write-Host 'Hello'").unwrap();
        assert_eq!(output, "Hello");
    }

    #[test]
    fn test_executor_execute_success() {
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();
        let success = ps.execute("Write-Host 'Test'").is_ok();
        assert!(success);
    }

    #[test]
    fn test_executor_execute_batch() {
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();
        let commands = ["Write-Host 'A'", "Write-Host 'B'"];
        let script = commands.join("; ");
        let output = ps.execute_with_timeout(&script, Duration::from_secs(10))
            .map(|r| r.output)
            .unwrap_or_default();
        assert!(output.contains("A") || output.contains("B"));
    }

    #[test]
    fn test_executor_execute_hidden() {
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();
        let success = ps.execute("Write-Host 'Hidden'").is_ok();
        assert!(success);
    }

    #[test]
    fn test_executor_execute_with_timeout() {
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();
        let result = ps.execute_with_timeout("Write-Host 'Quick'", Duration::from_secs(5)).unwrap();
        assert_eq!(result.output, "Quick");
    }

    #[test]
    fn test_persistent_session() {
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();

        println!("{}", ps.get_status());

        let result = ps.execute_with_timeout("Write-Output 'Hello'", Duration::from_secs(5)).unwrap();
        assert_eq!(result.output, "Hello");

        let result = ps.execute_with_timeout("Write-Output 'World'", Duration::from_secs(5)).unwrap();
        assert_eq!(result.output, "World");

        println!("{}", ps.get_status());
    }

    #[test]
    fn test_persistent_environment_variable() {
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();

        let test_var = format!("TEST_VAR_{}", std::process::id());
        ps.execute_with_timeout(&format!("$env:{} = 'test_value'", test_var), Duration::from_secs(10))
            .map(|r| r.output)
            .unwrap_or_default();
        
        let value = ps.execute_with_timeout(&format!("Write-Output $env:{}", test_var), Duration::from_secs(10))
            .map(|r| r.output)
            .unwrap_or_default();
        assert_eq!(value, "test_value");

        println!("{}", ps.get_status());
    }

    #[test]
    fn test_persistent_batch_execution() {
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();

        let commands = ["Write-Output 'A'", "Write-Output 'B'"];
        let script = commands.join("; ");
        let output = ps.execute(&script).unwrap();
        
        assert!(output.contains("A"));
        assert!(output.contains("B"));

        println!("{}", ps.get_status());
    }

    #[test]
    fn test_persistent_timeout() {
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();

        let result = ps.execute_with_timeout("Write-Output 'Quick'", Duration::from_secs(5));
        assert!(result.is_ok());

        println!("{}", ps.get_status());
    }

    #[test]
    fn test_persistent_health_check() {
        let powershell = PowerShell::global();
        let ps = powershell.lock().unwrap();

        assert!(ps.is_alive());
        assert!(ps.is_available());

        let status = ps.get_status();
        println!("{}", status);
        assert!(status.is_alive);
        assert!(status.persistent_mode);

        drop(ps);
        
        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();
        ps.execute_with_timeout("Write-Output 'Test'", Duration::from_secs(5)).unwrap();

        let status = ps.get_status();
        println!("{}", status);
        assert!(status.command_count >= 1);
    }

    #[test]
    fn test_persistent_performance() {
        use std::time::Instant;

        let powershell = PowerShell::global();
        let mut ps = powershell.lock().unwrap();

        let start = Instant::now();
        for i in 0..10 {
            let _ = ps.execute_with_timeout(&format!("Write-Output 'Test{}'", i), Duration::from_secs(5)).unwrap();
        }
        let persistent_duration = start.elapsed();

        println!("持久会话耗时: {:?}", persistent_duration);
        println!("{}", ps.get_status());

        assert!(persistent_duration < Duration::from_secs(5));
    }

    #[test]
    fn test_status_display() {
        let status = PowerShellStatus::new(true);
        println!("{}", status);
        assert!(status.is_available);
        assert!(!status.persistent_mode);
    }

    #[test]
    fn test_error() {
        let err = PowerShellError::Timeout(Duration::from_secs(5));
        assert!(err.is_timeout());
        assert!(!err.is_not_available());

        let err = PowerShellError::NotAvailable;
        assert!(err.is_not_available());
        assert!(!err.is_timeout());
    }

    #[test]
    fn test_global_manager() {
        let powershell = PowerShell::global();
        assert!(powershell.lock().unwrap().is_available());
    }

    #[test]
    fn test_execute() {
        let result = execute("Write-Output 'Hello World'");
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "Hello World");
    }

    #[test]
    fn test_status() {
        let status = get_status();
        assert!(status.is_available);
        assert!(status.persistent_mode);
    }

    #[test]
    fn test_process_reuse() {
        let status1 = get_status();
        let initial_count = status1.command_count;
        
        let result1 = execute("Write-Output 'Test 1'");
        assert!(result1.is_ok());
        let status2 = get_status();
        assert_eq!(status2.command_count, initial_count + 1);
        
        let result2 = execute("Write-Output 'Test 2'");
        assert!(result2.is_ok());
        let status3 = get_status();
        assert_eq!(status3.command_count, initial_count + 2);
        
        assert!(status3.persistent_mode);
    }

    #[test]
    fn test_environment_persistence() {
        let test_var = format!("TEST_VAR_{}", std::process::id());
        let set_cmd = format!("$env:{} = 'test_value'", test_var);
        let get_cmd = format!("Write-Output $env:{}", test_var);
        
        let _ = execute(&set_cmd);
        
        let result = execute(&get_cmd);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "test_value");
        
        let result2 = execute(&get_cmd);
        assert!(result2.is_ok());
        assert_eq!(result2.unwrap(), "test_value");
    }
}
