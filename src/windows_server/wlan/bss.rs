use std::ptr;
use windows::core::GUID;
use windows::Win32::NetworkManagement::WiFi::{
    WlanGetNetworkBssList, WlanFreeMemory,
    WLAN_BSS_LIST, WLAN_BSS_ENTRY, DOT11_SSID,
    DOT11_BSS_TYPE, dot11_BSS_type_infrastructure,
};

use super::{check_result, WlanHandle, WlanError};

#[derive(Debug, Clone)]
pub struct BssEntry {
    pub ssid: String,
    pub bssid: [u8; 6],
    pub rssi: i32,
    pub signal_quality: u32,
    pub channel: u32,
    pub phy_type: i32,
}

impl BssEntry {
    pub fn bssid_str(&self) -> String {
        format!(
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            self.bssid[0], self.bssid[1], self.bssid[2],
            self.bssid[3], self.bssid[4], self.bssid[5]
        )
    }
}

pub fn get_bss_list(
    handle: &WlanHandle,
    interface_guid: &GUID,
    ssid: Option<&str>,
) -> Result<Vec<BssEntry>, WlanError> {
    let mut bss_list_ptr: *mut WLAN_BSS_LIST = ptr::null_mut();

    let dot11_ssid: Option<DOT11_SSID> = if let Some(ssid_str) = ssid {
        let bytes = ssid_str.as_bytes();
        if bytes.len() > 32 {
            return Err(WlanError::new(0, "SSID长度超过32字节"));
        }
        let mut ssid_data = [0u8; 32];
        ssid_data[..bytes.len()].copy_from_slice(bytes);
        Some(DOT11_SSID {
            uSSIDLength: bytes.len() as u32,
            ucSSID: ssid_data,
        })
    } else {
        None
    };

    unsafe {
        let result = WlanGetNetworkBssList(
            handle.handle(),
            interface_guid,
            dot11_ssid.as_ref().map(|s| s as *const DOT11_SSID),
            dot11_BSS_type_infrastructure,
            false,
            None,
            &mut bss_list_ptr,
        );
        check_result(result)?;

        if bss_list_ptr.is_null() {
            return Ok(Vec::new());
        }

        let bss_list = &*bss_list_ptr;
        let entries: Vec<BssEntry> = std::slice::from_raw_parts(
            bss_list.wlanBssEntries.as_ptr(),
            bss_list.dwNumberOfItems as usize
        )
        .iter()
        .filter_map(parse_bss_entry)
        .collect();

        WlanFreeMemory(bss_list_ptr as _);

        Ok(entries)
    }
}

fn parse_bss_entry(entry: &WLAN_BSS_ENTRY) -> Option<BssEntry> {
    let dot11_ssid = &entry.dot11Ssid;
    if dot11_ssid.uSSIDLength == 0 || dot11_ssid.uSSIDLength > 32 {
        return None;
    }
    let ssid_bytes = &dot11_ssid.ucSSID[..dot11_ssid.uSSIDLength as usize];
    let ssid = String::from_utf8_lossy(ssid_bytes).to_string();

    if ssid.is_empty() {
        return None;
    }

    Some(BssEntry {
        ssid,
        bssid: entry.dot11Bssid,
        rssi: entry.lRssi,
        signal_quality: entry.uLinkQuality,
        channel: entry.ulChCenterFrequency,
        phy_type: entry.dot11BssPhyType.0,
    })
}

pub fn find_best_bss_for_ssid<'a>(entries: &'a [BssEntry], ssid: &str) -> Option<&'a BssEntry> {
    entries
        .iter()
        .filter(|e| e.ssid == ssid)
        .max_by_key(|e| e.rssi)
}

pub fn find_best_bss_for_ssids<'a>(entries: &'a [BssEntry], ssids: &[&'a str]) -> Option<(&'a str, &'a BssEntry)> {
    let mut best: Option<(&'a str, &'a BssEntry)> = None;
    
    for &ssid in ssids {
        if let Some(entry) = find_best_bss_for_ssid(entries, ssid) {
            match &best {
                None => best = Some((ssid, entry)),
                Some((_, best_entry)) => {
                    if entry.rssi > best_entry.rssi {
                        best = Some((ssid, entry));
                    }
                }
            }
        }
    }
    
    best
}
