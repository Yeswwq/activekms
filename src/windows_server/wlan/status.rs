use std::ptr;
use windows::core::GUID;
use windows::Win32::NetworkManagement::WiFi::{
    WlanQueryInterface, WlanFreeMemory, WLAN_CONNECTION_ATTRIBUTES,
    WLAN_INTF_OPCODE,
};

use super::{check_result, WlanHandle, WlanError};

const IF_TYPE_IEEE80211: u32 = 71;
const IF_TYPE_ETHERNET_CSMACD: u32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkType {
    Ethernet,
    Wireless,
    Unknown,
}

impl NetworkType {
    pub fn to_chinese(&self) -> &'static str {
        match self {
            NetworkType::Ethernet => "以太网",
            NetworkType::Wireless => "无线网络",
            NetworkType::Unknown => "未知网络",
        }
    }
    
    pub fn has_network(&self) -> bool {
        matches!(self, NetworkType::Ethernet | NetworkType::Wireless)
    }
}

#[derive(Debug, Clone)]
pub struct ConnectionStatus {
    pub is_connected: bool,
    pub is_authenticating: bool,
    pub is_associating: bool,
    pub is_discovering: bool,
    pub is_connecting: bool,
    pub interface_state: u32,
    pub ssid: Option<String>,
    pub signal_quality: Option<u32>,
}

pub fn get_connection_status(handle: &WlanHandle, interface_guid: &GUID) -> Result<ConnectionStatus, WlanError> {
    let mut data_ptr: *mut std::ffi::c_void = ptr::null_mut();
    let mut data_size: u32 = 0;

    unsafe {
        let result = WlanQueryInterface(
            handle.handle(),
            interface_guid,
            WLAN_INTF_OPCODE(7),
            None,
            &mut data_size,
            &mut data_ptr,
            None,
        );

        if result != 0 {
            return Ok(ConnectionStatus {
                is_connected: false,
                is_authenticating: false,
                is_associating: false,
                is_discovering: false,
                is_connecting: false,
                interface_state: 0,
                ssid: None,
                signal_quality: None,
            });
        }

        if data_ptr.is_null() {
            return Ok(ConnectionStatus {
                is_connected: false,
                is_authenticating: false,
                is_associating: false,
                is_discovering: false,
                is_connecting: false,
                interface_state: 0,
                ssid: None,
                signal_quality: None,
            });
        }

        let conn_attrs = &*(data_ptr as *const WLAN_CONNECTION_ATTRIBUTES);
        let state = conn_attrs.isState.0;
        
        let is_connected = state == 1;
        let is_authenticating = state == 7;
        let is_associating = state == 5;
        let is_discovering = state == 6;
        let is_connecting = is_associating || is_discovering || is_authenticating;

        let ssid = if is_connected {
            let dot11_ssid = &conn_attrs.wlanAssociationAttributes.dot11Ssid;
            if dot11_ssid.uSSIDLength > 0 && dot11_ssid.uSSIDLength <= 32 {
                let ssid_bytes = &dot11_ssid.ucSSID[..dot11_ssid.uSSIDLength as usize];
                Some(String::from_utf8_lossy(ssid_bytes).to_string())
            } else {
                None
            }
        } else {
            None
        };

        let signal_quality = if is_connected {
            Some(conn_attrs.wlanAssociationAttributes.wlanSignalQuality)
        } else {
            None
        };

        let interface_state = conn_attrs.isState.0 as u32;

        WlanFreeMemory(data_ptr);

        Ok(ConnectionStatus {
            is_connected,
            is_authenticating,
            is_associating,
            is_discovering,
            is_connecting,
            interface_state,
            ssid,
            signal_quality,
        })
    }
}


fn get_connected_adapter_type() -> Option<NetworkType> {
    unsafe {
        let adapters = get_network_adapters().ok()?;
        for adapter in adapters {
            if adapter.is_connected {
                return Some(match adapter.if_type {
                    IF_TYPE_IEEE80211 => NetworkType::Wireless,
                    IF_TYPE_ETHERNET_CSMACD => NetworkType::Ethernet,
                    _ => NetworkType::Unknown,
                });
            }
        }
        None
    }
}

pub fn is_wireless_connection() -> bool {
    get_connected_adapter_type() == Some(NetworkType::Wireless)
}

pub fn get_current_network_type() -> NetworkType {
    get_connected_adapter_type().unwrap_or(NetworkType::Unknown)
}

#[derive(Debug)]
struct AdapterInfo {
    if_type: u32,
    is_connected: bool,
}

#[cfg(windows)]
unsafe fn get_network_adapters() -> Result<Vec<AdapterInfo>, WlanError> {
    use windows::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS,
        IP_ADAPTER_ADDRESSES_LH,
    };

    let mut buffer_size: u32 = 0;
    let _ = GetAdaptersAddresses(
        0,
        GAA_FLAG_INCLUDE_GATEWAYS,
        None,
        None,
        &mut buffer_size,
    );

    if buffer_size == 0 {
        return Ok(Vec::new());
    }

    let mut buffer: Vec<u8> = vec![0; buffer_size as usize];
    let adapter_addresses = buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;

    let result = GetAdaptersAddresses(
        0,
        GAA_FLAG_INCLUDE_GATEWAYS,
        None,
        Some(adapter_addresses),
        &mut buffer_size,
    );

    if result != 0 {
        return Ok(Vec::new());
    }

    let mut adapters = Vec::new();
    let mut current = adapter_addresses;

    while !current.is_null() {
        let adapter = &*current;
        let is_connected = adapter.OperStatus.0 == 1;
        
        adapters.push(AdapterInfo {
            if_type: adapter.IfType,
            is_connected,
        });

        current = adapter.Next;
    }

    Ok(adapters)
}

#[cfg(not(windows))]
fn get_network_adapters() -> Result<Vec<AdapterInfo>, WlanError> {
    Ok(Vec::new())
}
