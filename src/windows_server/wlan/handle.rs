use std::ptr;
use windows::core::GUID;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    WlanCloseHandle, WlanEnumInterfaces, WlanOpenHandle,
    WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST,
};

use super::{check_result, WlanError, WLAN_API_VERSION_2_0};

pub struct WlanHandle {
    handle: HANDLE,
    #[allow(dead_code)]
    negotiated_version: u32,
}

impl WlanHandle {
    pub fn open() -> Result<Self, WlanError> {
        let mut negotiated_version = 0u32;
        let mut handle = HANDLE::default();

        unsafe {
            let result = WlanOpenHandle(
                WLAN_API_VERSION_2_0,
                None,
                &mut negotiated_version,
                &mut handle,
            );
            check_result(result)?;
        }

        Ok(Self {
            handle,
            negotiated_version,
        })
    }

    pub fn get_interface_guid(&self) -> Result<GUID, WlanError> {
        let interfaces = self.enum_interfaces()?;
        if interfaces.is_empty() {
            return Err(WlanError::new(0, "未找到无线网卡"));
        }

        Ok(interfaces[0].InterfaceGuid)
    }

    pub fn enum_interfaces(&self) -> Result<Vec<WLAN_INTERFACE_INFO>, WlanError> {
        let mut interface_list_ptr: *mut WLAN_INTERFACE_INFO_LIST = ptr::null_mut();

        unsafe {
            let result = WlanEnumInterfaces(self.handle, None, &mut interface_list_ptr);
            check_result(result)?;

            if interface_list_ptr.is_null() {
                return Ok(Vec::new());
            }

            let interface_list = &*interface_list_ptr;
            let interfaces: Vec<WLAN_INTERFACE_INFO> = (0..interface_list.dwNumberOfItems)
                .map(|i| interface_list.InterfaceInfo[i as usize])
                .collect();

            windows::Win32::NetworkManagement::WiFi::WlanFreeMemory(interface_list_ptr as _);

            Ok(interfaces)
        }
    }

    pub fn handle(&self) -> HANDLE {
        self.handle
    }

    #[allow(dead_code)]
    pub fn negotiated_version(&self) -> u32 {
        self.negotiated_version
    }
}

impl Drop for WlanHandle {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = WlanCloseHandle(self.handle, None);
            }
        }
    }
}
