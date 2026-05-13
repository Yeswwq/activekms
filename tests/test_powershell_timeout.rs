use std::time::{Duration, Instant};
use activekms::utils::super_powershell::{execute, execute_with_timeout, get_status, PowerShellStatus};

#[test]
fn test_process_reuse_verification() {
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
    assert!(status3.is_alive);
}

#[test]
fn test_environment_variable_persistence() {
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

#[test]
fn test_process_status_consistency() {
    let status = get_status();
    
    assert!(status.is_available);
    assert!(status.persistent_mode);
    assert!(status.is_alive);
}

#[test]
fn test_timeout_control_quick_command() {
    let start = Instant::now();
    let result = execute_with_timeout("Write-Output 'Quick'", Duration::from_secs(5));
    let duration = start.elapsed();
    
    assert!(result.is_ok());
    assert!(duration < Duration::from_secs(2));
    
    let execute_result = result.unwrap();
    assert_eq!(execute_result.output, "Quick");
}

#[test]
fn test_timeout_control_exact_timeout() {
    let timeout_duration = Duration::from_secs(3);
    let command = "Start-Sleep -Seconds 5; Write-Output 'Should not appear'";
    
    let start = Instant::now();
    let result = execute_with_timeout(command, timeout_duration);
    let duration = start.elapsed();
    
    assert!(result.is_err());
    let error = result.unwrap_err();
    assert!(error.is_timeout());
    
    assert!(duration >= timeout_duration);
    assert!(duration < timeout_duration + Duration::from_millis(500));
}

#[test]
fn test_timeout_control_slow_command() {
    let timeout_duration = Duration::from_secs(2);
    let command = "Start-Sleep -Seconds 10; Write-Output 'Too slow'";
    
    let start = Instant::now();
    let result = execute_with_timeout(command, timeout_duration);
    let duration = start.elapsed();
    
    assert!(result.is_err());
    let error = result.unwrap_err();
    assert!(error.is_timeout());
    
    assert!(duration >= timeout_duration);
    assert!(duration < Duration::from_secs(3));
}

#[test]
fn test_timeout_control_with_output() {
    let command = "Write-Output 'Before'; Start-Sleep -Milliseconds 100; Write-Output 'After'";
    let result = execute_with_timeout(command, Duration::from_secs(5));
    
    assert!(result.is_ok());
    let output = result.unwrap();
    assert!(output.output.contains("Before"));
    assert!(output.output.contains("After"));
}

#[test]
fn test_timeout_boundary() {
    let timeout = Duration::from_millis(500);
    let command = "Start-Sleep -Milliseconds 300; Write-Output 'Success'";
    
    let result = execute_with_timeout(command, timeout);
    assert!(result.is_ok());
    
    let timeout2 = Duration::from_millis(200);
    let command2 = "Start-Sleep -Milliseconds 300; Write-Output 'Fail'";
    
    let result2 = execute_with_timeout(command2, timeout2);
    assert!(result2.is_err());
    assert!(result2.unwrap_err().is_timeout());
}

#[test]
fn test_process_reuse_after_timeout() {
    let status1 = get_status();
    let count_before = status1.command_count;
    
    let timeout_result = execute_with_timeout(
        "Start-Sleep -Seconds 5",
        Duration::from_millis(100)
    );
    assert!(timeout_result.is_err());
    
    let status2 = get_status();
    assert!(status2.is_alive);
    assert!(status2.persistent_mode);
    
    let success_result = execute("Write-Output 'After timeout'");
    assert!(success_result.is_ok());
    
    let status3 = get_status();
    assert!(status3.is_alive);
    assert!(status3.command_count > count_before);
}

#[test]
fn test_concurrent_timeout_handling() {
    let mut handles = vec![];
    
    for i in 0..3 {
        let handle = std::thread::spawn(move || {
            let cmd = format!("Write-Output 'Concurrent {}'", i);
            execute_with_timeout(&cmd, Duration::from_secs(5))
        });
        handles.push(handle);
    }
    
    for handle in handles {
        let result = handle.join().unwrap();
        assert!(result.is_ok());
    }
    
    let status = get_status();
    assert!(status.is_alive);
}

#[test]
fn test_timeout_error_message() {
    let timeout = Duration::from_secs(1);
    let result = execute_with_timeout("Start-Sleep -Seconds 10", timeout);
    
    assert!(result.is_err());
    let error = result.unwrap_err();
    let error_msg = error.to_string();
    
    assert!(error_msg.contains("超时"));
    assert!(error.is_timeout());
}

#[test]
fn test_performance_with_reuse() {
    let start = Instant::now();
    
    for i in 0..10 {
        let _ = execute(&format!("Write-Output 'Test {}'", i));
    }
    
    let duration = start.elapsed();
    
    assert!(duration < Duration::from_secs(3));
    
    let status = get_status();
    assert!(status.persistent_mode);
}

#[test]
fn test_long_running_command_timeout() {
    let timeout = Duration::from_secs(1);
    let command = "for ($i=0; $i -lt 100; $i++) { Start-Sleep -Milliseconds 50; Write-Output $i }";
    
    let start = Instant::now();
    let result = execute_with_timeout(command, timeout);
    let duration = start.elapsed();
    
    assert!(result.is_err());
    assert!(result.unwrap_err().is_timeout());
    assert!(duration < Duration::from_secs(2));
}
