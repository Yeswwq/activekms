use crate::error::ActiveKmsError;
use std::time::{Duration, Instant};
use windows::core::GUID;
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::System::Power::{
    PowerGetActiveScheme, PowerSetActiveScheme, PowerWriteACValueIndex, PowerWriteDCValueIndex,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_SET_VALUE,
    REG_DWORD,
};

pub struct PowerConfigResult {
    pub errors: Vec<String>,
    pub duration: Duration,
}

impl PowerConfigResult {
    pub fn format_duration(&self) -> String {
        format!("{}ms", self.duration.as_millis())
    }

    pub fn is_success(&self) -> bool {
        self.errors.is_empty()
    }
}

pub const GUID_VIDEO_SUBGROUP: GUID = GUID::from_u128(0x7516B95F_F776_4464_8C53_06167F40CC99);
pub const GUID_SLEEP_SUBGROUP: GUID = GUID::from_u128(0x238C9FA8_0AAD_41ED_83F4_97BE242C8F20);
pub const GUID_DISK_SUBGROUP: GUID = GUID::from_u128(0x0012EE47_9041_4B5D_9B77_535FBA8B1442);
pub const SYSTEM_BUTTON_SUBGROUP: GUID = GUID::from_u128(0x4F971E89_EEBD_4455_A8DE_9E59040E7347);

pub const GUID_MONITOR_TIMEOUT: GUID = GUID::from_u128(0x3C0BC021_C8A8_4E07_A973_6B14CBCB2B7E);
pub const GUID_STANDBY_TIMEOUT: GUID = GUID::from_u128(0x29F6C1DB_86DA_48C5_9FDB_F2B67B1F44DA);
pub const GUID_DISK_TIMEOUT: GUID = GUID::from_u128(0x6738E2C4_E8A5_4A42_B16A_E040E769756E);
pub const GUID_HIBERNATE_TIMEOUT: GUID = GUID::from_u128(0x9D7815A6_7EE4_497E_8888_515A05F02364);

pub const POWER_BUTTON_SETTING: GUID = GUID::from_u128(0x7648EFA3_DD9C_4E3E_B566_50F929386280);
pub const SLEEP_BUTTON_SETTING: GUID = GUID::from_u128(0x96996BC0_AD50_47EC_923B_6F41874DD9EB);
pub const LID_CLOSE_SETTING: GUID = GUID::from_u128(0x5CA83367_6E45_459F_A27B_476B1D01C936);
pub const START_MENU_BUTTON_SETTING: GUID = GUID::from_u128(0xA7066653_8D6C_40A8_910E_A1F54B84C7E5);

pub const SCHEME_BALANCED: GUID = GUID::from_u128(0x381B4222_F694_41F0_9685_FF5BB260DF2E);
pub const SCHEME_POWER_SAVER: GUID = GUID::from_u128(0xA1841308_3541_4FAB_BC81_F71556F20B4A);
pub const SCHEME_HIGH_PERFORMANCE: GUID = GUID::from_u128(0x8C5E7FDA_E8BF_4A96_9A85_A6E23A8C635C);

const HIBERNATE_ENABLED_KEY: &str = r"System\CurrentControlSet\Control\Power";
const HIBERNATE_VALUE_NAME: &str = "HibernateEnabled";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ButtonAction {
    DoNothing = 0,
    Sleep = 1,
    Hibernate = 2,
    Shutdown = 3,
    TurnOffDisplay = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum StartMenuButtonAction {
    Sleep = 0,
    Hibernate = 1,
    Shutdown = 2,
}

pub struct PowerManager;

impl PowerManager {
    pub fn get_active_scheme() -> Result<GUID, ActiveKmsError> {
        unsafe {
            let mut guid_ptr: *mut GUID = std::ptr::null_mut();
            let result = PowerGetActiveScheme(None, &mut guid_ptr);

            if result.0 != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "获取活动电源方案失败: 错误码 {}",
                    result.0
                )));
            }

            if guid_ptr.is_null() {
                return Err(ActiveKmsError::Other("获取活动电源方案失败: 指针为空".to_string()));
            }

            let guid = *guid_ptr;
            let _ = LocalFree(Some(HLOCAL(guid_ptr as *mut _)));

            Ok(guid)
        }
    }

    pub fn set_active_scheme(guid: &GUID) -> Result<(), ActiveKmsError> {
        unsafe {
            let result = PowerSetActiveScheme(None, Some(guid as *const GUID as *const _));

            if result.0 != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "设置电源方案失败: 错误码 {}",
                    result.0
                )));
            }

            Ok(())
        }
    }

    pub fn set_high_performance() -> Result<(), ActiveKmsError> {
        Self::set_active_scheme(&SCHEME_HIGH_PERFORMANCE)
    }

    pub fn set_balanced() -> Result<(), ActiveKmsError> {
        Self::set_active_scheme(&SCHEME_BALANCED)
    }

    pub fn set_power_saver() -> Result<(), ActiveKmsError> {
        Self::set_active_scheme(&SCHEME_POWER_SAVER)
    }

    fn set_timeout_value(
        scheme: &GUID,
        subgroup: &GUID,
        setting: &GUID,
        ac_value: u32,
        dc_value: u32,
        timeout_name: &str,
    ) -> Result<(), ActiveKmsError> {
        unsafe {
            let ac_result = PowerWriteACValueIndex(
                None,
                scheme,
                Some(subgroup),
                Some(setting),
                ac_value,
            );

            if ac_result.0 != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "设置 {} AC 超时失败: 错误码 {}",
                    timeout_name, ac_result.0
                )));
            }

            let dc_result = PowerWriteDCValueIndex(
                None,
                scheme,
                Some(subgroup),
                Some(setting),
                dc_value,
            );

            if dc_result != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "设置 {} DC 超时失败: 错误码 {}",
                    timeout_name, dc_result
                )));
            }
        }

        Ok(())
    }

    fn configure_scheme_timeouts(scheme: &GUID, _scheme_name: &str) -> Result<(), ActiveKmsError> {
        Self::set_timeout_value(
            scheme,
            &GUID_VIDEO_SUBGROUP,
            &GUID_MONITOR_TIMEOUT,
            0,
            0,
            "显示器超时",
        )?;

        Self::set_timeout_value(
            scheme,
            &GUID_SLEEP_SUBGROUP,
            &GUID_STANDBY_TIMEOUT,
            0,
            0,
            "睡眠超时",
        )?;

        Self::set_timeout_value(
            scheme,
            &GUID_DISK_SUBGROUP,
            &GUID_DISK_TIMEOUT,
            0,
            0,
            "磁盘超时",
        )?;

        Self::set_timeout_value(
            scheme,
            &GUID_SLEEP_SUBGROUP,
            &GUID_HIBERNATE_TIMEOUT,
            0,
            0,
            "休眠超时",
        )?;

        Self::set_active_scheme(scheme)?;

        Ok(())
    }

    fn set_button_action_ac(
        scheme_guid: &GUID,
        setting_guid: &GUID,
        action: ButtonAction,
    ) -> Result<(), ActiveKmsError> {
        unsafe {
            let result = PowerWriteACValueIndex(
                None,
                scheme_guid,
                Some(&SYSTEM_BUTTON_SUBGROUP),
                Some(setting_guid),
                action as u32,
            );

            if result.0 != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "设置按钮动作(交流)失败: 错误码 {}",
                    result.0
                )));
            }

            Ok(())
        }
    }

    fn set_button_action_dc(
        scheme_guid: &GUID,
        setting_guid: &GUID,
        action: ButtonAction,
    ) -> Result<(), ActiveKmsError> {
        unsafe {
            let result = PowerWriteDCValueIndex(
                None,
                scheme_guid,
                Some(&SYSTEM_BUTTON_SUBGROUP),
                Some(setting_guid),
                action as u32,
            );

            if result != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "设置按钮动作(直流)失败: 错误码 {}",
                    result
                )));
            }

            Ok(())
        }
    }

    pub fn set_power_button_action(scheme_guid: &GUID, ac_action: ButtonAction, dc_action: ButtonAction) -> Result<(), ActiveKmsError> {
        Self::set_button_action_ac(scheme_guid, &POWER_BUTTON_SETTING, ac_action)?;
        Self::set_button_action_dc(scheme_guid, &POWER_BUTTON_SETTING, dc_action)?;
        Self::set_active_scheme(scheme_guid)?;
        Ok(())
    }

    pub fn set_sleep_button_action(scheme_guid: &GUID, ac_action: ButtonAction, dc_action: ButtonAction) -> Result<(), ActiveKmsError> {
        Self::set_button_action_ac(scheme_guid, &SLEEP_BUTTON_SETTING, ac_action)?;
        Self::set_button_action_dc(scheme_guid, &SLEEP_BUTTON_SETTING, dc_action)?;
        Self::set_active_scheme(scheme_guid)?;
        Ok(())
    }

    pub fn set_lid_close_action(scheme_guid: &GUID, ac_action: ButtonAction, dc_action: ButtonAction) -> Result<(), ActiveKmsError> {
        Self::set_button_action_ac(scheme_guid, &LID_CLOSE_SETTING, ac_action)?;
        Self::set_button_action_dc(scheme_guid, &LID_CLOSE_SETTING, dc_action)?;
        Self::set_active_scheme(scheme_guid)?;
        Ok(())
    }

    pub fn set_start_menu_button_action(scheme_guid: &GUID, ac_action: StartMenuButtonAction, dc_action: StartMenuButtonAction) -> Result<(), ActiveKmsError> {
        unsafe {
            let result = PowerWriteACValueIndex(
                None,
                scheme_guid,
                Some(&SYSTEM_BUTTON_SUBGROUP),
                Some(&START_MENU_BUTTON_SETTING),
                ac_action as u32,
            );

            if result.0 != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "设置「开始」菜单按钮动作(交流)失败: 错误码 {}",
                    result.0
                )));
            }

            let result = PowerWriteDCValueIndex(
                None,
                scheme_guid,
                Some(&SYSTEM_BUTTON_SUBGROUP),
                Some(&START_MENU_BUTTON_SETTING),
                dc_action as u32,
            );

            if result != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "设置「开始」菜单按钮动作(直流)失败: 错误码 {}",
                    result
                )));
            }

            Self::set_active_scheme(scheme_guid)?;
            Ok(())
        }
    }

    fn configure_scheme_buttons(scheme: &GUID, scheme_name: &str) -> Result<(), ActiveKmsError> {
        Self::set_power_button_action(scheme, ButtonAction::Shutdown, ButtonAction::Shutdown)
            .map_err(|e| ActiveKmsError::Other(format!("{} - 电源按钮: {}", scheme_name, e)))?;
        
        Self::set_sleep_button_action(scheme, ButtonAction::TurnOffDisplay, ButtonAction::TurnOffDisplay)
            .map_err(|e| ActiveKmsError::Other(format!("{} - 睡眠按钮: {}", scheme_name, e)))?;
        
        Self::set_lid_close_action(scheme, ButtonAction::DoNothing, ButtonAction::DoNothing)
            .map_err(|e| ActiveKmsError::Other(format!("{} - 合盖动作: {}", scheme_name, e)))?;
        
        Self::set_start_menu_button_action(scheme, StartMenuButtonAction::Shutdown, StartMenuButtonAction::Shutdown)
            .map_err(|e| ActiveKmsError::Other(format!("{} - 「开始」菜单电源按钮: {}", scheme_name, e)))?;
        
        Ok(())
    }

    fn disable_hibernate_registry() -> Result<(), ActiveKmsError> {
        unsafe {
            let mut hkey: HKEY = HKEY::default();
            let subkey: Vec<u16> = HIBERNATE_ENABLED_KEY
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();

            let result = RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                windows::core::PCWSTR(subkey.as_ptr()),
                Some(0),
                KEY_SET_VALUE,
                &mut hkey,
            );

            if result.0 != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "打开注册表键失败: 错误码 {}",
                    result.0
                )));
            }

            let value_name: Vec<u16> = HIBERNATE_VALUE_NAME
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();

            let hibernate_value: u32 = 0;
            let result = RegSetValueExW(
                hkey,
                windows::core::PCWSTR(value_name.as_ptr()),
                Some(0),
                REG_DWORD,
                Some(&hibernate_value.to_le_bytes()),
            );

            let _ = RegCloseKey(hkey);

            if result.0 != 0 {
                return Err(ActiveKmsError::Other(format!(
                    "设置休眠注册表值失败: 错误码 {}",
                    result.0
                )));
            }

            Ok(())
        }
    }

    pub fn configure_all_schemes() -> PowerConfigResult {
        let start_time = Instant::now();
        let schemes = [
            (&SCHEME_BALANCED, "平衡"),
            (&SCHEME_POWER_SAVER, "节能"),
            (&SCHEME_HIGH_PERFORMANCE, "高性能"),
        ];

        let mut errors = Vec::new();

        for (guid, name) in &schemes {
            if let Err(e) = Self::configure_scheme_timeouts(guid, name) {
                errors.push(format!("{} 方案超时: {}", name, e));
            }
            
            if let Err(e) = Self::configure_scheme_buttons(guid, name) {
                errors.push(format!("{} 方案按钮: {}", name, e));
            }
        }

        if let Err(e) = Self::set_balanced() {
            errors.push(format!("切换平衡方案: {}", e));
        }

        if let Err(e) = Self::disable_hibernate_registry() {
            errors.push(format!("关闭休眠: {}", e));
        }

        let duration = start_time.elapsed();

        PowerConfigResult { errors, duration }
    }

    pub fn guid_to_string(guid: &GUID) -> String {
        format!(
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            guid.data1,
            guid.data2,
            guid.data3,
            guid.data4[0],
            guid.data4[1],
            guid.data4[2],
            guid.data4[3],
            guid.data4[4],
            guid.data4[5],
            guid.data4[6],
            guid.data4[7]
        )
    }
}

pub fn configure_all_power_schemes() -> anyhow::Result<PowerConfigResult> {
    Ok(PowerManager::configure_all_schemes())
}

pub fn disable_hibernation() -> anyhow::Result<PowerConfigResult> {
    let start_time = Instant::now();
    let mut errors = Vec::new();

    if let Err(e) = PowerManager::disable_hibernate_registry() {
        errors.push(format!("关闭休眠失败: {}", e));
    }

    let duration = start_time.elapsed();

    Ok(PowerConfigResult { errors, duration })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_active_scheme() {
        let guid = PowerManager::get_active_scheme().unwrap();
        println!("Active power scheme: {}", PowerManager::guid_to_string(&guid));
    }
}
