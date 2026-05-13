#![allow(unused_imports)]

mod handle;
mod scan;
mod connect;
mod status;
mod config;
mod manager;
mod profile;
mod profile_list;
mod tcp_check;
mod bss;
mod reason_code;
mod capability;
mod notification;
mod cache;

pub use handle::WlanHandle;
pub use scan::{scan_networks, scan_networks_with_log, NetworkInfo, find_network_by_ssid, find_best_network_by_ssid, find_best_network_from_list, filter_connectable_networks, WlanNotification};
pub use connect::{disconnect_wifi, connect_with_profile, delete_wifi_profile, connect_wifi_with_algorithm, connect_wifi_v2};
pub use status::{get_connection_status, ConnectionStatus, NetworkType, is_wireless_connection, get_current_network_type};
pub use tcp_check::{check_network_connectivity_fast, check_network_connectivity_full, check_network_connectivity_full_with_log, check_network_connectivity_with_retry, check_network_connectivity_with_retry_log, is_network_available, TcpChecker, ConnectivityResult};
pub use config::{WifiConfigs, WifiConfig};
pub use manager::{WifiManager, handle_network_connection};
pub use profile::{create_profile_xml_with_algorithm, auth_algorithm_to_string, cipher_algorithm_to_string};
pub use profile_list::{get_all_profiles, delete_all_profiles};
pub use bss::{get_bss_list, find_best_bss_for_ssid, find_best_bss_for_ssids, BssEntry};
pub use reason_code::{reason_code_to_string, get_wlan_error_message};
pub use capability::{get_interface_capability, InterfaceCapability};
pub use cache::WlanCacheManager;
pub use notification::ScanNotifier;

pub use windows::Win32::NetworkManagement::WiFi::{DOT11_AUTH_ALGORITHM, DOT11_CIPHER_ALGORITHM};

use windows::Win32::Foundation::ERROR_SUCCESS;
pub use crate::error::WlanError;

const WLAN_API_VERSION_2_0: u32 = 2;

fn check_result(code: u32) -> Result<(), WlanError> {
    if code == ERROR_SUCCESS.0 {
        Ok(())
    } else {
        Err(WlanError::new(code, format!("Windows 错误代码: {}", code)))
    }
}
