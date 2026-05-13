use std::ptr;
use windows::core::{GUID, PCWSTR};
use windows::Win32::NetworkManagement::WiFi::{
    WlanConnect, WlanDisconnect, WlanDeleteProfile, 
    WLAN_CONNECTION_PARAMETERS,
    WLAN_CONNECTION_MODE, dot11_BSS_type_infrastructure, WLAN_CONNECTION_HIDDEN_NETWORK,
    DOT11_AUTH_ALGORITHM, DOT11_CIPHER_ALGORITHM, DOT11_BSSID_LIST,
};

use super::{check_result, profile, WlanHandle, WlanError, WifiConfig, reason_code::reason_code_to_string};

pub fn connect_wifi_with_algorithm(
    handle: &WlanHandle,
    interface_guid: &GUID,
    config: &WifiConfig,
    auth_algorithm: DOT11_AUTH_ALGORITHM,
    cipher_algorithm: DOT11_CIPHER_ALGORITHM,
) -> Result<(), WlanError> {
    validate_config(config)?;
    
    let profile_xml = profile::create_profile_xml_with_algorithm(config, auth_algorithm, cipher_algorithm);
    
    if profile_xml.is_empty() {
        return Err(WlanError::new(0, "无法创建WiFi配置文件：缺少加密算法信息"));
    }
    
    connect_with_profile_xml(handle, interface_guid, &profile_xml, &config.ssid)
}

fn validate_config(config: &WifiConfig) -> Result<(), WlanError> {
    let ssid_bytes = config.ssid.as_bytes();
    if ssid_bytes.len() > 32 {
        return Err(WlanError::new(0, "SSID 长度超过 32 字节"));
    }
    Ok(())
}

fn connect_with_profile_xml(
    handle: &WlanHandle,
    interface_guid: &GUID,
    profile_xml: &str,
    profile_name: &str,
) -> Result<(), WlanError> {
    let reason_code = profile::set_profile(handle, interface_guid, profile_xml)?;

    let profile_name_wide: Vec<u16> = profile_name.encode_utf16().chain(std::iter::once(0)).collect();

    let connection_params = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: WLAN_CONNECTION_MODE(0),
        strProfile: PCWSTR(profile_name_wide.as_ptr()),
        pDot11Ssid: ptr::null_mut(),
        pDesiredBssidList: ptr::null_mut(),
        dot11BssType: dot11_BSS_type_infrastructure,
        dwFlags: WLAN_CONNECTION_HIDDEN_NETWORK,
    };

    unsafe {
        let result = WlanConnect(
            handle.handle(),
            interface_guid,
            &connection_params,
            None,
        );
        if result != 0 {
            return Err(WlanError::with_reason(result, "WiFi连接失败", Some(reason_code)));
        }
    }

    Ok(())
}

pub fn connect_with_profile(
    handle: &WlanHandle,
    interface_guid: &GUID,
    profile_name: &str,
) -> Result<(), WlanError> {
    let profile_name_wide: Vec<u16> = profile_name.encode_utf16().chain(std::iter::once(0)).collect();

    let connection_params = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: WLAN_CONNECTION_MODE(0),
        strProfile: PCWSTR(profile_name_wide.as_ptr()),
        pDot11Ssid: ptr::null_mut(),
        pDesiredBssidList: ptr::null_mut(),
        dot11BssType: dot11_BSS_type_infrastructure,
        dwFlags: WLAN_CONNECTION_HIDDEN_NETWORK,
    };

    unsafe {
        let result = WlanConnect(
            handle.handle(),
            interface_guid,
            &connection_params,
            None,
        );
        if result != 0 {
            return Err(WlanError::with_reason(result, "WiFi连接失败", None));
        }
    }

    Ok(())
}

pub fn connect_wifi_v2(
    handle: &WlanHandle,
    interface_guid: &GUID,
    config: &WifiConfig,
    auth_algorithm: DOT11_AUTH_ALGORITHM,
    cipher_algorithm: DOT11_CIPHER_ALGORITHM,
    preferred_bssid: Option<[u8; 6]>,
) -> Result<(), WlanError> {
    validate_config(config)?;
    
    let profile_xml = profile::create_profile_xml_with_algorithm(config, auth_algorithm, cipher_algorithm);
    
    if profile_xml.is_empty() {
        return Err(WlanError::new(0, "无法创建WiFi配置文件：缺少加密算法信息"));
    }
    
    let reason_code = profile::set_profile(handle, interface_guid, &profile_xml)?;

    let profile_name_wide: Vec<u16> = config.ssid.encode_utf16().chain(std::iter::once(0)).collect();

    let bssid_list = preferred_bssid.map(|bssid| {
        DOT11_BSSID_LIST {
            Header: windows::Win32::NetworkManagement::Ndis::NDIS_OBJECT_HEADER {
                Type: 0x83,
                Revision: 1,
                Size: std::mem::size_of::<DOT11_BSSID_LIST>() as u16,
            },
            uNumOfEntries: 1,
            uTotalNumOfEntries: 1,
            BSSIDs: bssid,
        }
    });

    let bssid_list_ptr = bssid_list.as_ref().map(|b| b as *const DOT11_BSSID_LIST as *mut DOT11_BSSID_LIST).unwrap_or(ptr::null_mut());

    let connection_params = WLAN_CONNECTION_PARAMETERS {
        wlanConnectionMode: WLAN_CONNECTION_MODE(0),
        strProfile: PCWSTR(profile_name_wide.as_ptr()),
        pDot11Ssid: ptr::null_mut(),
        pDesiredBssidList: bssid_list_ptr,
        dot11BssType: dot11_BSS_type_infrastructure,
        dwFlags: WLAN_CONNECTION_HIDDEN_NETWORK,
    };

    unsafe {
        let result = WlanConnect(
            handle.handle(),
            interface_guid,
            &connection_params,
            None,
        );
        if result != 0 {
            return Err(WlanError::with_reason(result, "WiFi连接失败(V2)", Some(reason_code)));
        }
    }

    Ok(())
}

pub fn disconnect_wifi(handle: &WlanHandle, interface_guid: &GUID) -> Result<(), WlanError> {
    unsafe {
        let result = WlanDisconnect(handle.handle(), interface_guid, None);
        if result != 0 {
            return Err(WlanError::with_reason(result, "断开WiFi连接失败", None));
        }
    }

    Ok(())
}

pub fn delete_wifi_profile(handle: &WlanHandle, interface_guid: &GUID, profile_name: &str) -> Result<(), WlanError> {
    let profile_name_wide: Vec<u16> = profile_name.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let result = WlanDeleteProfile(
            handle.handle(),
            interface_guid,
            PCWSTR(profile_name_wide.as_ptr()),
            None,
        );
        if result != 0 {
            return Err(WlanError::with_reason(result, "删除WiFi配置文件失败", None));
        }
    }

    Ok(())
}
