use std::ptr;
use windows::core::PCWSTR;
use windows::Win32::NetworkManagement::WiFi::{
    WlanDeleteProfile, WlanFreeMemory, WlanGetProfileList,
    WLAN_PROFILE_INFO_LIST,
};

use super::{check_result, WlanHandle, WlanError};

pub fn get_all_profiles(
    handle: &WlanHandle,
    interface_guid: &windows::core::GUID,
) -> Result<Vec<String>, WlanError> {
    unsafe {
        let mut profile_list_ptr: *mut WLAN_PROFILE_INFO_LIST = ptr::null_mut();

        let result = WlanGetProfileList(
            handle.handle(),
            interface_guid,
            None,
            &mut profile_list_ptr,
        );
        check_result(result)?;

        if profile_list_ptr.is_null() {
            return Ok(Vec::new());
        }

        let profile_list = &*profile_list_ptr;
        let mut profiles = Vec::new();

        let profile_infos = std::slice::from_raw_parts(
            profile_list.ProfileInfo.as_ptr(),
            profile_list.dwNumberOfItems as usize
        );

        for profile_info in profile_infos {
            let null_pos = profile_info.strProfileName
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(profile_info.strProfileName.len());
            
            let profile_name = String::from_utf16_lossy(
                &profile_info.strProfileName[..null_pos]
            );
            
            profiles.push(profile_name);
        }

        WlanFreeMemory(profile_list_ptr as _);

        Ok(profiles)
    }
}

pub fn delete_all_profiles(
    handle: &WlanHandle,
    interface_guid: &windows::core::GUID,
) -> Result<usize, WlanError> {
    let profiles = get_all_profiles(handle, interface_guid)?;
    let mut deleted_count = 0;

    for profile_name in &profiles {
        let profile_name_wide: Vec<u16> = profile_name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let result = WlanDeleteProfile(
                handle.handle(),
                interface_guid,
                PCWSTR(profile_name_wide.as_ptr()),
                None,
            );

            if result == 0 {
                deleted_count += 1;
            }
        }
    }

    Ok(deleted_count)
}
