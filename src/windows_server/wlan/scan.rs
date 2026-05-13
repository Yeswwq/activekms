use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::ptr;
use std::time::{Duration, Instant};
use windows::core::GUID;
use windows::Win32::NetworkManagement::WiFi::{
    WlanGetAvailableNetworkList, WlanScan,
    WLAN_AVAILABLE_NETWORK_LIST, WLAN_AVAILABLE_NETWORK_CONNECTED,
    DOT11_AUTH_ALGORITHM, DOT11_CIPHER_ALGORITHM, 
};

use super::{check_result, WlanHandle, WlanError, profile::{auth_algorithm_to_string, cipher_algorithm_to_string}};
use super::cache::WlanCacheManager;
use crate::console::{AppEvent, LogHelper};
use std::sync::mpsc::Sender;

#[derive(Debug, Clone)]
pub struct NetworkInfo {
    pub ssid: String,
    pub signal_quality: u32,
    pub is_connected: bool,
    pub is_secure: bool,
    pub is_connectable: bool,
    pub not_connectable_reason: u32,
    pub profile_name: Option<String>,
    pub auth_algorithm: DOT11_AUTH_ALGORITHM,
    pub cipher_algorithm: DOT11_CIPHER_ALGORITHM,
    pub bssid_count: u32,
}

impl NetworkInfo {
    pub fn auth_algorithm_str(&self) -> &'static str {
        auth_algorithm_to_string(self.auth_algorithm)
    }
    
    pub fn cipher_algorithm_str(&self) -> &'static str {
        cipher_algorithm_to_string(self.cipher_algorithm)
    }
    
    pub fn can_connect(&self) -> bool {
        self.is_connectable && self.not_connectable_reason == 0
    }
    
    pub fn not_connectable_reason_str(&self) -> &'static str {
        match self.not_connectable_reason {
            0 => "可连接",
            1 => "配置文件不匹配",
            2 => "网络不可用",
            3 => "信号强度不足",
            4 => "认证不兼容",
            5 => "加密不兼容",
            6 => "策略限制",
            7 => "用户限制",
            8 => "系统限制",
            _ => "未知原因",
        }
    }
}

#[derive(Debug, Clone)]
pub enum WlanNotification {
    ScanComplete,
    ScanFail(u32),
    ConnectionStart(String),
    ConnectionComplete(String, u32),
    ConnectionFail(String, u32),
    Disconnected(String, u32),
    Authenticating(String),
    Associated(String),
    Connected(String),
    SignalQualityChange(u32),
    Unknown(u32, u32),
}

pub fn scan_networks(handle: &WlanHandle, interface_guid: &GUID) -> Result<Vec<NetworkInfo>, WlanError> {
    let cache_manager = WlanCacheManager::default();
    scan_networks_with_log(handle, interface_guid, None, &cache_manager)
}

pub fn scan_networks_with_log(
    handle: &WlanHandle,
    interface_guid: &GUID,
    sender: Option<&Sender<AppEvent>>,
    cache_manager: &WlanCacheManager,
) -> Result<Vec<NetworkInfo>, WlanError> {
    if let Some(s) = sender {
        LogHelper::info(s, "尝试获取WiFi网络列表（优先使用本地缓存）...");
    }
    
    if let Some(networks) = cache_manager.get_networks() {
        if let Some(s) = sender {
            LogHelper::info(s, format!("使用本地缓存，发现 {} 个WiFi网络", networks.len()));
        }
        return Ok(networks);
    }
    
    if let Some(s) = sender {
        LogHelper::info(s, "尝试获取WiFi网络列表（优先使用系统缓存）...");
    }
    
    let networks = get_available_networks(handle, interface_guid)?;
    
    if !networks.is_empty() {
        if let Some(s) = sender {
            LogHelper::info(s, format!("从系统缓存获取到 {} 个WiFi网络", networks.len()));
        }
        
        cache_manager.update(networks.clone());
        
        return Ok(networks);
    }
    
    if let Some(s) = sender {
        LogHelper::info(s, "系统缓存为空，开始主动扫描WiFi网络...");
    }
    
    let scan_result = perform_smart_scan(handle, interface_guid, sender)?;
    
    if !scan_result.is_empty() {
        cache_manager.update(scan_result.clone());
    }
    
    Ok(scan_result)
}

fn perform_smart_scan(
    handle: &WlanHandle,
    interface_guid: &GUID,
    sender: Option<&Sender<AppEvent>>,
) -> Result<Vec<NetworkInfo>, WlanError> {
    const MAX_SCAN_ATTEMPTS: usize = 2;
    const BASE_WAIT_TIME_MS: u64 = 2000;
    const MAX_WAIT_TIME_MS: u64 = 4000;
    
    for attempt in 0..MAX_SCAN_ATTEMPTS {
        unsafe {
            let result = WlanScan(handle.handle(), interface_guid, None, None, None);
            check_result(result)?;
        }
        
        let wait_time = calculate_adaptive_wait_time(attempt, BASE_WAIT_TIME_MS, MAX_WAIT_TIME_MS);
        
        if let Some(s) = sender {
            LogHelper::debug(s, format!("扫描尝试 {}，智能等待 {:?}（基于微软规范：4秒内完成）", 
                attempt + 1, wait_time
            ));
        }
        
        let start = Instant::now();
        
        while start.elapsed() < wait_time {
            std::thread::sleep(Duration::from_millis(200));
            
            let networks = get_available_networks(handle, interface_guid)?;
            if !networks.is_empty() {
                if let Some(s) = sender {
                    LogHelper::info(s, format!("扫描完成，发现 {} 个WiFi网络（耗时 {:?}）", 
                        networks.len(), start.elapsed()
                    ));
                }
                return Ok(networks);
            }
            
            if start.elapsed() > Duration::from_millis(1500) {
                if let Some(s) = sender {
                    LogHelper::debug(s, format!("扫描进行中...（已等待 {:?}）", start.elapsed()));
                }
            }
        }
        
        if let Some(s) = sender {
            LogHelper::debug(s, format!("扫描尝试 {} 完成，等待 {:?}，未发现网络", 
                attempt + 1, start.elapsed()
            ));
        }
    }
    
    if let Some(s) = sender {
        LogHelper::warning(s, "所有扫描尝试完成，未发现WiFi网络");
    }
    
    Ok(Vec::new())
}

fn calculate_adaptive_wait_time(attempt: usize, base_ms: u64, max_ms: u64) -> Duration {
    let wait_time = base_ms + (attempt as u64 * 1000);
    Duration::from_millis(wait_time.min(max_ms))
}

fn get_available_networks(handle: &WlanHandle, interface_guid: &GUID) -> Result<Vec<NetworkInfo>, WlanError> {
    let mut network_list_ptr: *mut WLAN_AVAILABLE_NETWORK_LIST = ptr::null_mut();

    unsafe {
        let result = WlanGetAvailableNetworkList(
            handle.handle(),
            interface_guid,
            0,
            None,
            &mut network_list_ptr,
        );
        check_result(result)?;

        if network_list_ptr.is_null() {
            return Ok(Vec::new());
        }

        let network_list = &*network_list_ptr;
        let networks: Vec<NetworkInfo> = std::slice::from_raw_parts(
            network_list.Network.as_ptr(),
            network_list.dwNumberOfItems as usize
        )
        .iter()
        .filter_map(parse_network_info)
        .collect();

        windows::Win32::NetworkManagement::WiFi::WlanFreeMemory(network_list_ptr as _);

        Ok(networks)
    }
}

fn parse_network_info(network: &windows::Win32::NetworkManagement::WiFi::WLAN_AVAILABLE_NETWORK) -> Option<NetworkInfo> {
    let dot11_ssid = &network.dot11Ssid;
    if dot11_ssid.uSSIDLength == 0 || dot11_ssid.uSSIDLength > 32 {
        return None;
    }
    let ssid_bytes = &dot11_ssid.ucSSID[..dot11_ssid.uSSIDLength as usize];
    let ssid = String::from_utf8_lossy(ssid_bytes).to_string();

    if ssid.is_empty() {
        return None;
    }

    let profile_name = if network.strProfileName[0] != 0 {
        let null_pos = network.strProfileName
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(network.strProfileName.len());
        let profile_name_wide: Vec<u16> = network.strProfileName
            .iter()
            .take(null_pos)
            .copied()
            .collect();
        Some(OsString::from_wide(&profile_name_wide).to_string_lossy().to_string())
    } else {
        None
    };

    let is_connected = (network.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED) != 0;
    let is_secure = network.bSecurityEnabled.as_bool();
    let is_connectable = network.bNetworkConnectable.as_bool();

    Some(NetworkInfo {
        ssid,
        signal_quality: network.wlanSignalQuality,
        is_connected,
        is_secure,
        is_connectable,
        not_connectable_reason: network.wlanNotConnectableReason,
        profile_name,
        auth_algorithm: network.dot11DefaultAuthAlgorithm,
        cipher_algorithm: network.dot11DefaultCipherAlgorithm,
        bssid_count: network.uNumberOfBssids,
    })
}

pub fn find_network_by_ssid<'a>(networks: &'a [NetworkInfo], ssid: &str) -> Option<&'a NetworkInfo> {
    networks.iter().find(|n| n.ssid == ssid)
}

pub fn find_best_network_by_ssid<'a>(networks: &'a [NetworkInfo], ssid: &str) -> Option<&'a NetworkInfo> {
    networks
        .iter()
        .filter(|n| n.ssid == ssid && n.can_connect())
        .max_by_key(|n| n.signal_quality)
}

pub fn find_best_network_from_list<'a>(networks: &'a [NetworkInfo], ssids: &[&str]) -> Option<&'a NetworkInfo> {
    networks
        .iter()
        .filter(|n| ssids.contains(&n.ssid.as_str()) && n.can_connect())
        .max_by_key(|n| n.signal_quality)
}

#[allow(dead_code)]
pub fn filter_connectable_networks(networks: &[NetworkInfo]) -> Vec<&NetworkInfo> {
    networks.iter().filter(|n| n.can_connect()).collect()
}
