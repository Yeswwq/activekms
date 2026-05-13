use std::time::{Duration, Instant};
use activekms::windows_server::kms::KmsActivator;

#[test]
fn test_kms_activator_timeout_is_20_seconds() {
    let activator = KmsActivator::new();
    
    let timeout_field = activator.timeout;
    assert_eq!(timeout_field, Duration::from_secs(20));
}

#[test]
fn test_kms_activator_creation() {
    let activator = KmsActivator::new();
    
    assert_eq!(activator.timeout, Duration::from_secs(20));
}

#[test]
fn test_kms_default_timeout() {
    let activator = KmsActivator::default();
    
    assert_eq!(activator.timeout, Duration::from_secs(20));
}

#[test]
fn test_kms_extract_tool() {
    let activator = KmsActivator::new();
    let temp_dir = std::env::temp_dir();
    
    let result = activator.extract_kms_tool(&temp_dir);
    assert!(result.is_ok());
    
    if let Ok(temp_path) = result {
        assert!(temp_path.exists());
        assert!(temp_path.to_string_lossy().ends_with(".exe"));
        
        let metadata = std::fs::metadata(&temp_path);
        assert!(metadata.is_ok());
        assert!(metadata.unwrap().len() > 0);
    }
}

#[test]
fn test_kms_timeout_boundary() {
    let activator = KmsActivator::new();
    
    assert!(activator.timeout <= Duration::from_secs(20));
    assert!(activator.timeout >= Duration::from_secs(10));
}

#[test]
fn test_kms_timeout_not_30_seconds() {
    let activator = KmsActivator::new();
    
    assert_ne!(activator.timeout, Duration::from_secs(30));
}

#[test]
fn test_kms_timeout_precision() {
    let activator = KmsActivator::new();
    let expected = Duration::from_secs(20);
    
    assert_eq!(activator.timeout.as_secs(), expected.as_secs());
    assert_eq!(activator.timeout.as_millis(), expected.as_millis());
}

#[test]
fn test_kms_timeout_with_instant() {
    let activator = KmsActivator::new();
    let start = Instant::now();
    
    let deadline = start + activator.timeout;
    
    assert!(deadline > start);
    assert!(deadline.duration_since(start) == Duration::from_secs(20));
}

#[test]
fn test_kms_timeout_comparison() {
    let activator = KmsActivator::new();
    
    assert!(activator.timeout < Duration::from_secs(30));
    assert!(activator.timeout > Duration::from_secs(15));
    assert!(activator.timeout == Duration::from_secs(20));
}

#[test]
fn test_kms_multiple_instances_same_timeout() {
    let activator1 = KmsActivator::new();
    let activator2 = KmsActivator::new();
    let activator3 = KmsActivator::default();
    
    assert_eq!(activator1.timeout, activator2.timeout);
    assert_eq!(activator2.timeout, activator3.timeout);
    assert_eq!(activator1.timeout, Duration::from_secs(20));
}

#[test]
fn test_kms_timeout_is_reasonable() {
    let activator = KmsActivator::new();
    
    assert!(activator.timeout >= Duration::from_secs(10), "Timeout should be at least 10 seconds");
    assert!(activator.timeout <= Duration::from_secs(30), "Timeout should be at most 30 seconds");
}
