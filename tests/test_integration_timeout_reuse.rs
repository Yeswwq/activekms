use std::time::{Duration, Instant};
use activekms::utils::super_powershell::{execute, execute_with_timeout, get_status};

#[test]
fn test_integration_process_reuse_and_timeout() {
    let status1 = get_status();
    let initial_count = status1.command_count;
    
    let result1 = execute("Write-Output 'Test 1'");
    assert!(result1.is_ok());
    
    let timeout_result = execute_with_timeout(
        "Start-Sleep -Seconds 5",
        Duration::from_millis(100)
    );
    assert!(timeout_result.is_err());
    assert!(timeout_result.unwrap_err().is_timeout());
    
    let result2 = execute("Write-Output 'Test 2'");
    assert!(result2.is_ok());
    
    let status2 = get_status();
    assert!(status2.is_alive);
    assert!(status2.persistent_mode);
    assert!(status2.command_count >= initial_count + 2);
}

#[test]
fn test_integration_multiple_timeouts() {
    let status_before = get_status();
    let count_before = status_before.command_count;
    
    for i in 0..3 {
        let result = execute_with_timeout(
            "Start-Sleep -Seconds 2",
            Duration::from_millis(100)
        );
        assert!(result.is_err());
        assert!(result.unwrap_err().is_timeout());
    }
    
    let status_after = get_status();
    assert!(status_after.is_alive);
    assert!(status_after.command_count >= count_before + 3);
    
    let success_result = execute("Write-Output 'Recovery test'");
    assert!(success_result.is_ok());
}

#[test]
fn test_integration_timeout_does_not_break_reuse() {
    let status1 = get_status();
    assert!(status1.persistent_mode);
    
    let _ = execute("Write-Output 'Before timeout'");
    
    let _ = execute_with_timeout(
        "Start-Sleep -Seconds 5",
        Duration::from_millis(100)
    );
    
    let status2 = get_status();
    assert!(status2.is_alive);
    assert!(status2.persistent_mode);
    
    let result = execute("Write-Output 'After timeout'");
    assert!(result.is_ok());
    
    let status3 = get_status();
    assert!(status3.is_alive);
    assert!(status3.persistent_mode);
}

#[test]
fn test_integration_environment_survives_timeout() {
    let test_var = format!("TEST_VAR_{}", std::process::id());
    let set_cmd = format!("$env:{} = 'before_timeout'", test_var);
    let get_cmd = format!("Write-Output $env:{}", test_var);
    
    let _ = execute(&set_cmd);
    
    let result1 = execute(&get_cmd);
    assert!(result1.is_ok());
    assert_eq!(result1.unwrap(), "before_timeout");
    
    let _ = execute_with_timeout(
        "Start-Sleep -Seconds 2",
        Duration::from_millis(100)
    );
    
    let result2 = execute(&get_cmd);
    assert!(result2.is_ok());
    assert_eq!(result2.unwrap(), "before_timeout");
}

#[test]
fn test_integration_rapid_timeout_recovery() {
    let start = Instant::now();
    
    for i in 0..5 {
        let timeout_result = execute_with_timeout(
            "Start-Sleep -Seconds 1",
            Duration::from_millis(50)
        );
        assert!(timeout_result.is_err());
        
        let success_result = execute(&format!("Write-Output 'Recovery {}'", i));
        assert!(success_result.is_ok());
    }
    
    let duration = start.elapsed();
    assert!(duration < Duration::from_secs(5));
    
    let status = get_status();
    assert!(status.is_alive);
    assert!(status.persistent_mode);
}

#[test]
fn test_integration_timeout_with_long_command() {
    let timeout = Duration::from_secs(1);
    let long_command = "1..100 | ForEach-Object { Start-Sleep -Milliseconds 50; $_ }";
    
    let start = Instant::now();
    let result = execute_with_timeout(long_command, timeout);
    let duration = start.elapsed();
    
    assert!(result.is_err());
    assert!(result.unwrap_err().is_timeout());
    assert!(duration < Duration::from_secs(2));
    
    let status = get_status();
    assert!(status.is_alive);
    
    let recovery = execute("Write-Output 'Recovered'");
    assert!(recovery.is_ok());
}

#[test]
fn test_integration_concurrent_mixed_operations() {
    let mut handles = vec![];
    
    for i in 0..2 {
        let handle = std::thread::spawn(move || {
            let cmd = format!("Write-Output 'Concurrent {}'", i);
            execute_with_timeout(&cmd, Duration::from_secs(5))
        });
        handles.push(handle);
    }
    
    for i in 0..2 {
        let handle = std::thread::spawn(move || {
            execute_with_timeout(
                "Start-Sleep -Seconds 2",
                Duration::from_millis(100)
            )
        });
        handles.push(handle);
    }
    
    let mut success_count = 0;
    let mut timeout_count = 0;
    
    for handle in handles {
        let result = handle.join().unwrap();
        if result.is_ok() {
            success_count += 1;
        } else if result.unwrap_err().is_timeout() {
            timeout_count += 1;
        }
    }
    
    assert_eq!(success_count, 2);
    assert_eq!(timeout_count, 2);
    
    let status = get_status();
    assert!(status.is_alive);
}

#[test]
fn test_integration_timeout_precision_under_load() {
    let timeout = Duration::from_millis(200);
    
    for _ in 0..3 {
        let _ = execute("Write-Output 'Load test'");
    }
    
    let start = Instant::now();
    let result = execute_with_timeout(
        "Start-Sleep -Seconds 5",
        timeout
    );
    let duration = start.elapsed();
    
    assert!(result.is_err());
    assert!(result.unwrap_err().is_timeout());
    
    let error_margin = duration.saturating_sub(timeout);
    assert!(error_margin < Duration::from_millis(300));
}

#[test]
fn test_integration_status_consistency_after_operations() {
    let initial_status = get_status();
    
    let _ = execute("Write-Output 'Test 1'");
    let _ = execute_with_timeout("Write-Output 'Test 2'", Duration::from_secs(5));
    let _ = execute_with_timeout("Start-Sleep -Seconds 2", Duration::from_millis(100));
    let _ = execute("Write-Output 'Test 3'");
    
    let final_status = get_status();
    
    assert!(final_status.is_alive);
    assert!(final_status.persistent_mode);
    assert!(final_status.is_available);
    assert!(final_status.command_count >= initial_status.command_count + 3);
}

#[test]
fn test_integration_timeout_does_not_affect_subsequent_commands() {
    let timeout_result = execute_with_timeout(
        "Start-Sleep -Seconds 5",
        Duration::from_millis(100)
    );
    assert!(timeout_result.is_err());
    
    let test_var = format!("POST_TIMEOUT_VAR_{}", std::process::id());
    let set_cmd = format!("$env:{} = 'post_timeout_value'", test_var);
    let get_cmd = format!("Write-Output $env:{}", test_var);
    
    let _ = execute(&set_cmd);
    let result = execute(&get_cmd);
    
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), "post_timeout_value");
}
