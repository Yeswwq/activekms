use std::ptr;
use windows::core::GUID;
use windows::Win32::NetworkManagement::WiFi::{
    WlanGetInterfaceCapability, WlanFreeMemory,
    WLAN_INTERFACE_CAPABILITY, WLAN_INTERFACE_TYPE,
};

use super::{check_result, WlanHandle, WlanError};

#[derive(Debug, Clone)]
pub struct InterfaceCapability {
    pub interface_type: String,
    pub dot11d_supported: bool,
    pub max_ssid_list_size: u32,
    pub max_bssid_list_size: u32,
    pub supported_phy_types: Vec<String>,
}

impl InterfaceCapability {
#[allow(dead_code)]
    pub fn supports_wpa3(&self) -> bool {
        self.supported_phy_types.iter().any(|t| t.contains("ax"))
    }
    
#[allow(dead_code)]
    pub fn supports_5ghz(&self) -> bool {
        self.supported_phy_types.iter().any(|t| t.contains("ac") || t.contains("n") || t.contains("ax"))
    }
}

#[allow(dead_code)]
pub fn get_interface_capability(
    handle: &WlanHandle,
    interface_guid: &GUID,
) -> Result<InterfaceCapability, WlanError> {
    let mut capability_ptr: *mut WLAN_INTERFACE_CAPABILITY = ptr::null_mut();

    unsafe {
        let result = WlanGetInterfaceCapability(
            handle.handle(),
            interface_guid,
            None,
            &mut capability_ptr,
        );
        check_result(result)?;

        if capability_ptr.is_null() {
            return Err(WlanError::new(0, "无法获取接口能力"));
        }

        let capability = &*capability_ptr;
        
        let interface_type = match capability.interfaceType {
            WLAN_INTERFACE_TYPE(0) => "以太网".to_string(),
            WLAN_INTERFACE_TYPE(1) => "令牌环".to_string(),
            WLAN_INTERFACE_TYPE(2) => "FDDI".to_string(),
            WLAN_INTERFACE_TYPE(3) => "WAN".to_string(),
            WLAN_INTERFACE_TYPE(4) => "局域网".to_string(),
            WLAN_INTERFACE_TYPE(5) => "WiFi".to_string(),
            _ => "未知".to_string(),
        };

        let phy_types: Vec<String> = (0..capability.dwNumberOfSupportedPhys)
            .map(|i| phy_type_to_string(capability.dot11PhyTypes[i as usize]))
            .collect();

        let result = InterfaceCapability {
            interface_type,
            dot11d_supported: capability.bDot11DSupported.as_bool(),
            max_ssid_list_size: capability.dwMaxDesiredSsidListSize,
            max_bssid_list_size: capability.dwMaxDesiredBssidListSize,
            supported_phy_types: phy_types,
        };

        WlanFreeMemory(capability_ptr as _);

        Ok(result)
    }
}

fn phy_type_to_string(phy_type: windows::Win32::NetworkManagement::WiFi::DOT11_PHY_TYPE) -> String {
    match phy_type.0 {
        1 => "FHSS (跳频扩频)".to_string(),
        2 => "DSSS (直接序列扩频)".to_string(),
        3 => "IR (红外线)".to_string(),
        4 => "OFDM (802.11a)".to_string(),
        5 => "HRDSSS (802.11b)".to_string(),
        6 => "ERP (802.11g)".to_string(),
        7 => "HT (802.11n)".to_string(),
        8 => "VHT (802.11ac)".to_string(),
        9 => "DMG (802.11ad)".to_string(),
        10 => "HE (802.11ax)".to_string(),
        11 => "EHT (802.11be)".to_string(),
        v if v < 0 => "IHV (厂商自定义)".to_string(),
        _ => "未知".to_string(),
    }
}
