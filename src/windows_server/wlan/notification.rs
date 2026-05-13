use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::NetworkManagement::WiFi::{
    WlanRegisterNotification, WLAN_NOTIFICATION_CALLBACK, L2_NOTIFICATION_DATA,
    WLAN_NOTIFICATION_SOURCE_ACM,
};

use super::{WlanHandle, WlanError};

pub struct ScanNotifier {
    scan_complete: Arc<Mutex<bool>>,
    scan_time: Arc<Mutex<Option<Instant>>>,
}

impl ScanNotifier {
    pub fn new() -> Self {
        Self {
            scan_complete: Arc::new(Mutex::new(false)),
            scan_time: Arc::new(Mutex::new(None)),
        }
    }

    pub fn register_notification(&self, handle: &WlanHandle) -> Result<(), WlanError> {
        let scan_complete = Arc::clone(&self.scan_complete);
        let scan_time = Arc::clone(&self.scan_time);

        let callback: WLAN_NOTIFICATION_CALLBACK = Some(Self::notification_callback);
        
        let context = Box::new((scan_complete, scan_time));
        let context_ptr = Box::into_raw(context) as *mut _;

        unsafe {
            let result = WlanRegisterNotification(
                handle.handle(),
                WLAN_NOTIFICATION_SOURCE_ACM,
                true,
                callback,
                Some(context_ptr),
                None,
                None,
            );

            if result != ERROR_SUCCESS.0 {
                return Err(WlanError::new(result, "注册通知失败".to_string()));
            }
        }

        Ok(())
    }

    pub fn wait_for_scan_complete(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        
        loop {
            if start.elapsed() >= timeout {
                return false;
            }

            {
                let complete = self.scan_complete.lock().unwrap();
                if *complete {
                    return true;
                }
            }

            std::thread::sleep(Duration::from_millis(100));
        }
    }

    pub fn reset(&self) {
        let mut complete = self.scan_complete.lock().unwrap();
        *complete = false;
        
        let mut time = self.scan_time.lock().unwrap();
        *time = None;
    }

    pub fn get_scan_time(&self) -> Option<Instant> {
        let time = self.scan_time.lock().unwrap();
        *time
    }

    unsafe extern "system" fn notification_callback(
        data: *mut L2_NOTIFICATION_DATA,
        context: *mut std::ffi::c_void,
    ) {
        if data.is_null() {
            return;
        }

        let notification_data = &*data;
        
        if notification_data.NotificationCode == WLAN_NOTIFICATION_ACM_SCAN_COMPLETE {
            let context = context as *mut (Arc<Mutex<bool>>, Arc<Mutex<Option<Instant>>>);
            if !context.is_null() {
                let (scan_complete, scan_time) = &*context;
                
                let mut complete = scan_complete.lock().unwrap();
                *complete = true;
                
                let mut time = scan_time.lock().unwrap();
                *time = Some(Instant::now());
            }
        }
    }
}

impl Drop for ScanNotifier {
    fn drop(&mut self) {
    }
}

const WLAN_NOTIFICATION_ACM_SCAN_COMPLETE: u32 = 7;
