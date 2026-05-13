use crate::error::{ActiveKmsError, ActivationError};
use windows::core::{PCWSTR, GUID};
use windows::Win32::Foundation::HLOCAL;
use windows::Win32::System::LibraryLoader::{LoadLibraryW, GetProcAddress};
use windows::Win32::System::Registry::{
    RegOpenKeyExW, RegQueryValueExW, RegCloseKey,
    HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, REG_VALUE_TYPE,
};

const WINDOWS_APP_ID: &str = "55c92734-d682-4d71-983e-d6ec3f16059f";
const OFFICE_APP_ID_2010: &str = "59a52881-a989-479d-af46-f275c6370663";
const OFFICE_APP_ID_2013: &str = "0ff1ce15-a989-479d-af46-f275c6370663";
const OFFICE_APP_ID_2016: &str = "0ff1ce15-a989-479d-af46-f275c6370663";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivationStatus {
    Activated,
    NotActivated,
    GracePeriod { days_remaining: u32 },
    Notification,
    ExtendedGrace,
    Unknown(String),
}

impl ActivationStatus {
    pub fn is_activated(&self) -> bool {
        matches!(self, ActivationStatus::Activated)
    }
    
    pub fn to_chinese(&self) -> String {
        match self {
            ActivationStatus::Activated => "已激活".to_string(),
            ActivationStatus::NotActivated => "未激活".to_string(),
            ActivationStatus::GracePeriod { days_remaining } => format!("宽限期 (剩余 {} 天)", days_remaining),
            ActivationStatus::Notification => "通知状态".to_string(),
            ActivationStatus::ExtendedGrace => "扩展宽限期".to_string(),
            ActivationStatus::Unknown(s) => format!("未知状态: {}", s),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivationType {
    Retail,
    OEM,
    VolumeKMSClient,
    VolumeKMSHost,
    DigitalLicense,
    ADBA,
    AVMA,
    Unknown,
}

impl ActivationType {
    pub fn from_description(description: &str) -> Self {
        let desc_upper = description.to_uppercase();
        
        if desc_upper.contains("VOLUME_KMSCLIENT") || desc_upper.contains("VOLUME:GVLK") {
            ActivationType::VolumeKMSClient
        } else if desc_upper.contains("VOLUME_KMS") || desc_upper.contains("VOLUME:KMS") {
            ActivationType::VolumeKMSHost
        } else if desc_upper.contains("OEM") {
            ActivationType::OEM
        } else if desc_upper.contains("RETAIL") {
            ActivationType::Retail
        } else if desc_upper.contains("VOLUME") {
            ActivationType::VolumeKMSClient
        } else {
            ActivationType::Unknown
        }
    }
    
    pub fn from_channel_and_description(channel: Option<&str>, description: Option<&str>) -> Self {
        if let Some(desc) = description {
            let from_desc = Self::from_description(desc);
            if from_desc != ActivationType::Unknown {
                return from_desc;
            }
        }
        
        if let Some(ch) = channel {
            let ch_upper = ch.to_uppercase();
            
            if ch_upper.contains("VOLUME:GVLK") || ch_upper.contains("VOLUME_KMSCLIENT") {
                return ActivationType::VolumeKMSClient;
            } else if ch_upper.contains("VOLUME:KMS") || ch_upper.contains("VOLUME_KMS") {
                return ActivationType::VolumeKMSHost;
            } else if ch_upper.contains("VOLUME") {
                return ActivationType::VolumeKMSClient;
            } else if ch_upper.contains("OEM") {
                return ActivationType::OEM;
            } else if ch_upper.contains("RETAIL") {
                return ActivationType::Retail;
            }
        }
        
        ActivationType::Unknown
    }
    
    pub fn to_chinese(&self) -> String {
        match self {
            ActivationType::Retail => "零售版".to_string(),
            ActivationType::OEM => "OEM版".to_string(),
            ActivationType::VolumeKMSClient => "批量版 (KMS客户端)".to_string(),
            ActivationType::VolumeKMSHost => "批量版 (KMS主机)".to_string(),
            ActivationType::DigitalLicense => "数字许可证".to_string(),
            ActivationType::ADBA => "Active Directory激活".to_string(),
            ActivationType::AVMA => "自动虚拟机激活".to_string(),
            ActivationType::Unknown => "未知类型".to_string(),
        }
    }
    
    pub fn to_english(&self) -> &str {
        match self {
            ActivationType::Retail => "Retail",
            ActivationType::OEM => "OEM",
            ActivationType::VolumeKMSClient => "Volume:GVLK",
            ActivationType::VolumeKMSHost => "Volume:KMS",
            ActivationType::DigitalLicense => "Digital License",
            ActivationType::ADBA => "ADBA",
            ActivationType::AVMA => "AVMA",
            ActivationType::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct WindowsActivationInfo {
    pub status: ActivationStatus,
    pub product_name: Option<String>,
    pub product_id: Option<String>,
    pub partial_product_key: Option<String>,
    pub license_status: Option<u32>,
    pub activation_type: Option<ActivationType>,
    pub channel: Option<String>,
    pub description: Option<String>,
    pub is_genuine: Option<bool>,
    pub sku_id: Option<String>,
    pub grace_time_minutes: Option<u32>,
    pub validity_expiration: Option<u64>,
    pub hr_reason: Option<i32>,
}

impl Default for WindowsActivationInfo {
    fn default() -> Self {
        Self {
            status: ActivationStatus::Unknown("未初始化".to_string()),
            product_name: None,
            product_id: None,
            partial_product_key: None,
            license_status: None,
            activation_type: None,
            channel: None,
            description: None,
            is_genuine: None,
            sku_id: None,
            grace_time_minutes: None,
            validity_expiration: None,
            hr_reason: None,
        }
    }
}

impl WindowsActivationInfo {
    pub fn is_activated(&self) -> bool {
        self.status.is_activated()
    }
    
    pub fn is_genuine(&self) -> bool {
        self.is_genuine.unwrap_or(false)
    }
    
    pub fn format_status(&self) -> String {
        self.status.to_chinese()
    }
    
    pub fn format_activation_type(&self) -> String {
        self.activation_type
            .as_ref()
            .map(|t| t.to_chinese())
            .unwrap_or_else(|| "未知".to_string())
    }
    
    pub fn format_summary(&self) -> String {
        let mut lines = vec![];
        lines.push(format!("激活状态: {}", self.format_status()));
        
        if let Some(ref name) = self.product_name {
            if let Ok(friendly_name) = ActivationManager::get_friendly_product_name() {
                lines.push(format!("产品名称: {}", friendly_name));
            } else {
                lines.push(format!("产品名称: {}", name));
            }
        }
        
        if let Some(ref id) = self.product_id {
            lines.push(format!("产品ID: {}", id));
        }
        
        if let Some(ref key) = self.partial_product_key {
            lines.push(format!("部分产品密钥: *****-{}", key));
        }
        
        if let Some(ref activation_type) = self.activation_type {
            lines.push(format!("激活类型: {}", activation_type.to_chinese()));
        }
        
        if let Some(ref channel) = self.channel {
            lines.push(format!("通道: {}", channel));
        }
        
        if let Some(is_genuine) = self.is_genuine {
            lines.push(format!("正版验证: {}", if is_genuine { "是" } else { "否" }));
        }
        
        if let Some(ref sku_id) = self.sku_id {
            lines.push(format!("SKU ID: {}", sku_id));
        }
        
        lines.join("\n")
    }
}

pub struct ActivationManager;

#[derive(Debug, Clone, Default)]
struct ProductSkuInfo {
    name: Option<String>,
    description: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct PKeyInfo {
    partial_product_key: Option<String>,
    channel: Option<String>,
    product_id: Option<String>,
}

impl ActivationManager {
    pub fn get_activation_status() -> Result<WindowsActivationInfo, ActiveKmsError> {
        #[cfg(windows)]
        {
            unsafe {
                let mut info = WindowsActivationInfo::default();
                
                let dll_names = ["slc.dll", "slcext.dll"];
                let mut hmodule = None;
                
                for dll_name in &dll_names {
                    let dll_name_wide: Vec<u16> = format!("{}\0", dll_name).encode_utf16().collect();
                    if let Ok(handle) = LoadLibraryW(PCWSTR(dll_name_wide.as_ptr())) {
                        hmodule = Some(handle);
                        break;
                    }
                }
                
                let hmodule = hmodule.ok_or_else(|| ActivationError::DllLoadFailed("slc.dll 或 slcext.dll".to_string()))?;
                
                let mut hslc: *mut std::ffi::c_void = std::ptr::null_mut();
                let sl_open = Self::get_sl_open_fn(hmodule)?;
                let sl_close = Self::get_sl_close_fn(hmodule)?;
                
                let result = sl_open(&mut hslc);
                if result != 0 {
                    return Err(ActivationError::api_failed("SLOpen", result as u32).into());
                }
                
                let app_id = GUID::try_from(WINDOWS_APP_ID)
                    .map_err(|e| ActivationError::invalid_data("Windows App ID", e.to_string()))?;
                
                let sku_ids = Self::get_sku_ids(hmodule, hslc, &app_id).unwrap_or_default();
                
                if sku_ids.is_empty() {
                    let (status, sku_id) = Self::query_license_status_for_app(hmodule, hslc, &app_id)?;
                    info.status = status;
                    info.sku_id = Some(format!("{:?}", sku_id));
                    
                    if let Ok(sku_info) = Self::get_product_sku_info(hmodule, hslc, &sku_id) {
                        info.product_name = sku_info.name;
                        info.description = sku_info.description.clone();
                        info.activation_type = Some(ActivationType::from_channel_and_description(
                            None,
                            sku_info.description.as_deref(),
                        ));
                    }
                    
                    if let Ok(pkey_info) = Self::get_pkey_info_for_sku(hmodule, hslc, &sku_id) {
                        info.partial_product_key = pkey_info.partial_product_key;
                        info.channel = pkey_info.channel;
                        info.product_id = pkey_info.product_id;
                    }
                } else {
                    let (status, sku_id) = Self::query_license_status_for_skus(hmodule, hslc, &sku_ids)?;
                    info.status = status;
                    info.sku_id = Some(format!("{:?}", sku_id));
                    
                    if let Ok(sku_info) = Self::get_product_sku_info(hmodule, hslc, &sku_id) {
                        info.product_name = sku_info.name;
                        info.description = sku_info.description.clone();
                        info.activation_type = Some(ActivationType::from_channel_and_description(
                            None,
                            sku_info.description.as_deref(),
                        ));
                    }
                    
                    if let Ok(pkey_info) = Self::get_pkey_info_for_sku(hmodule, hslc, &sku_id) {
                        info.partial_product_key = pkey_info.partial_product_key;
                        info.channel = pkey_info.channel.clone();
                        info.product_id = pkey_info.product_id;
                        
                        if info.activation_type.is_none() {
                            info.activation_type = Some(ActivationType::from_channel_and_description(
                                pkey_info.channel.as_deref(),
                                None,
                            ));
                        }
                    }
                }
                
                info.is_genuine = Self::check_genuine_status(hmodule, &app_id).ok();
                
                if info.status.is_activated() && Self::check_digital_license().unwrap_or(false) {
                    info.activation_type = Some(ActivationType::DigitalLicense);
                }
                
                sl_close(hslc);
                
                if info.product_name.is_none() {
                    info.product_name = Self::get_product_name().ok();
                }
                if info.product_id.is_none() {
                    info.product_id = Self::get_product_id().ok();
                }
                if info.partial_product_key.is_none() {
                    info.partial_product_key = Self::get_partial_product_key().ok();
                }
                
                if info.activation_type.is_none() {
                    if let Some(ref channel) = info.channel {
                        info.activation_type = Some(ActivationType::from_channel_and_description(
                            Some(channel.as_str()),
                            None,
                        ));
                    }
                }
                
                Ok(info)
            }
        }
        
        #[cfg(not(windows))]
        {
            Err(ActiveKmsError::Other("非 Windows 平台".to_string()))
        }
    }
    
    #[cfg(windows)]
    unsafe fn get_sl_open_fn(hmodule: windows::Win32::Foundation::HMODULE) 
        -> Result<extern "system" fn(*mut *mut std::ffi::c_void) -> i32, ActiveKmsError> 
    {
        let name = b"SLOpen\0";
        let ptr = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr()))
            .ok_or_else(|| ActivationError::FunctionNotFound("SLOpen".to_string()))?;
        Ok(std::mem::transmute::<unsafe extern "system" fn() -> isize, extern "system" fn(*mut *mut std::ffi::c_void) -> i32>(ptr))
    }
    
    #[cfg(windows)]
    unsafe fn get_sl_close_fn(hmodule: windows::Win32::Foundation::HMODULE) 
        -> Result<extern "system" fn(*mut std::ffi::c_void) -> (), ActiveKmsError> 
    {
        let name = b"SLClose\0";
        let ptr = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr()))
            .ok_or_else(|| ActivationError::FunctionNotFound("SLClose".to_string()))?;
        Ok(std::mem::transmute::<unsafe extern "system" fn() -> isize, extern "system" fn(*mut std::ffi::c_void) -> ()>(ptr))
    }
    
    #[cfg(windows)]
    unsafe fn get_sku_ids(
        hmodule: windows::Win32::Foundation::HMODULE,
        hslc: *mut std::ffi::c_void,
        app_id: &GUID,
    ) -> Result<Vec<GUID>, ActiveKmsError> {
        let name = b"SLGetSLIDList\0";
        let ptr = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr()))
            .ok_or_else(|| ActivationError::FunctionNotFound("SLGetSLIDList".to_string()))?;
        
        let sl_get_slid_list: extern "system" fn(
            *mut std::ffi::c_void,
            u32,
            *const GUID,
            u32,
            *mut u32,
            *mut *mut GUID,
        ) -> i32 = std::mem::transmute(ptr);
        
        let mut count: u32 = 0;
        let mut ids_ptr: *mut GUID = std::ptr::null_mut();
        
        const SLIDTYPE_PRODUCT_SKU: u32 = 0;
        const SLIDTYPE_APPLICATION: u32 = 2;
        
        let result = sl_get_slid_list(
            hslc,
            SLIDTYPE_APPLICATION,
            app_id,
            SLIDTYPE_PRODUCT_SKU,
            &mut count,
            &mut ids_ptr,
        );
        
        if result == 0 && !ids_ptr.is_null() && count > 0 {
            let ids: Vec<GUID> = std::slice::from_raw_parts(ids_ptr, count as usize).to_vec();
            windows::Win32::Foundation::LocalFree(Some(HLOCAL(ids_ptr as *mut _)));
            Ok(ids)
        } else {
            Ok(Vec::new())
        }
    }
    
    #[cfg(windows)]
    unsafe fn query_license_status_for_app(
        hmodule: windows::Win32::Foundation::HMODULE,
        hslc: *mut std::ffi::c_void,
        app_id: &GUID,
    ) -> Result<(ActivationStatus, GUID), ActiveKmsError> {
        let name = b"SLGetLicensingStatusInformation\0";
        let ptr = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr()))
            .ok_or_else(|| ActivationError::FunctionNotFound("SLGetLicensingStatusInformation".to_string()))?;
        
        let sl_get_licensing_status: extern "system" fn(
            *mut std::ffi::c_void,
            *const GUID,
            *const GUID,
            PCWSTR,
            *mut u32,
            *mut *mut SL_LICENSING_STATUS
        ) -> i32 = std::mem::transmute(ptr);
        
        let mut status_count: u32 = 0;
        let mut status_ptr: *mut SL_LICENSING_STATUS = std::ptr::null_mut();
        
        let result = sl_get_licensing_status(
            hslc,
            app_id,
            std::ptr::null(),
            PCWSTR::null(),
            &mut status_count,
            &mut status_ptr
        );
        
        if result == 0 && !status_ptr.is_null() && status_count > 0 {
            let mut found_activated = false;
            let mut best_status = ActivationStatus::NotActivated;
            let mut best_sku_id = GUID::zeroed();
            
            for i in 0..status_count as usize {
                let status = &*status_ptr.add(i);
                let current_status = Self::parse_licensing_status(status);
                let sku_id = status.sku_id;
                
                if matches!(current_status, ActivationStatus::Activated) {
                    found_activated = true;
                    best_status = current_status;
                    best_sku_id = sku_id;
                    break;
                } else if matches!(current_status, ActivationStatus::GracePeriod { .. }) {
                    if !matches!(best_status, ActivationStatus::Activated) {
                        best_status = current_status;
                        best_sku_id = sku_id;
                    }
                } else if matches!(best_status, ActivationStatus::NotActivated | ActivationStatus::Unknown(_)) {
                    best_status = current_status;
                    best_sku_id = sku_id;
                }
            }
            
            windows::Win32::Foundation::LocalFree(Some(HLOCAL(status_ptr as *mut _)));
            
            if found_activated {
                Ok((ActivationStatus::Activated, best_sku_id))
            } else {
                Ok((best_status, best_sku_id))
            }
        } else {
            Ok((ActivationStatus::Unknown(format!("获取许可状态失败 (错误码: 0x{:08X})", result)), GUID::zeroed()))
        }
    }
    
    #[cfg(windows)]
    unsafe fn query_license_status_for_skus(
        hmodule: windows::Win32::Foundation::HMODULE,
        hslc: *mut std::ffi::c_void,
        sku_ids: &[GUID],
    ) -> Result<(ActivationStatus, GUID), ActiveKmsError> {
        let name = b"SLGetLicensingStatusInformation\0";
        let ptr = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr()))
            .ok_or_else(|| ActivationError::FunctionNotFound("SLGetLicensingStatusInformation".to_string()))?;
        
        let sl_get_licensing_status: extern "system" fn(
            *mut std::ffi::c_void,
            *const GUID,
            *const GUID,
            PCWSTR,
            *mut u32,
            *mut *mut SL_LICENSING_STATUS
        ) -> i32 = std::mem::transmute(ptr);
        
        let mut best_status = ActivationStatus::NotActivated;
        let mut best_sku_id = GUID::zeroed();
        let mut found_activated = false;
        
        for sku_id in sku_ids {
            let mut status_count: u32 = 0;
            let mut status_ptr: *mut SL_LICENSING_STATUS = std::ptr::null_mut();
            
            let result = sl_get_licensing_status(
                hslc,
                std::ptr::null(),
                sku_id,
                PCWSTR::null(),
                &mut status_count,
                &mut status_ptr
            );
            
            if result == 0 && !status_ptr.is_null() && status_count > 0 {
                for i in 0..status_count as usize {
                    let status = &*status_ptr.add(i);
                    let current_status = Self::parse_licensing_status(status);
                    
                    if matches!(current_status, ActivationStatus::Activated) {
                        found_activated = true;
                        best_status = current_status;
                        best_sku_id = *sku_id;
                        break;
                    } else if matches!(current_status, ActivationStatus::GracePeriod { .. }) {
                        if !matches!(best_status, ActivationStatus::Activated) {
                            best_status = current_status;
                            best_sku_id = *sku_id;
                        }
                    } else if matches!(best_status, ActivationStatus::NotActivated | ActivationStatus::Unknown(_)) {
                        best_status = current_status;
                        best_sku_id = *sku_id;
                    }
                }
                
                windows::Win32::Foundation::LocalFree(Some(HLOCAL(status_ptr as *mut _)));
            }
            
            if found_activated {
                break;
            }
        }
        
        Ok((best_status, best_sku_id))
    }
    
    #[cfg(windows)]
    fn parse_licensing_status(status: &SL_LICENSING_STATUS) -> ActivationStatus {
        match status.e_status {
            SL_LICENSING_STATUS_LICENSED => ActivationStatus::Activated,
            SL_LICENSING_STATUS_UNLICENSED => ActivationStatus::NotActivated,
            SL_LICENSING_STATUS_IN_GRACE_PERIOD => {
                let days = status.dw_total_grace_days;
                ActivationStatus::GracePeriod { days_remaining: days }
            }
            SL_LICENSING_STATUS_NOTIFICATION => ActivationStatus::Notification,
            SL_LICENSING_STATUS_LAST => ActivationStatus::ExtendedGrace,
            _ => ActivationStatus::Unknown(format!("未知状态码: {}", status.e_status)),
        }
    }
    
    #[cfg(windows)]
    unsafe fn get_product_sku_info(
        hmodule: windows::Win32::Foundation::HMODULE,
        hslc: *mut std::ffi::c_void,
        sku_id: &GUID,
    ) -> Result<ProductSkuInfo, ActiveKmsError> {
        let name = b"SLGetProductSkuInformation\0";
        let ptr = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr()))
            .ok_or_else(|| ActivationError::FunctionNotFound("SLGetProductSkuInformation".to_string()))?;
        
        let sl_get_product_sku_info: extern "system" fn(
            *mut std::ffi::c_void,
            *const GUID,
            PCWSTR,
            *mut u32,
            *mut u32,
            *mut *mut u8,
        ) -> i32 = std::mem::transmute(ptr);
        
        let mut info = ProductSkuInfo::default();
        
        let name_str = "Name\0";
        let name_wide: Vec<u16> = name_str.encode_utf16().collect();
        let mut buffer_size: u32 = 0;
        let mut data_type: u32 = 0;
        let mut buffer_ptr: *mut u8 = std::ptr::null_mut();
        
        let result = sl_get_product_sku_info(
            hslc,
            sku_id,
            PCWSTR(name_wide.as_ptr()),
            &mut data_type,
            &mut buffer_size,
            &mut buffer_ptr,
        );
        
        if result == 0 && !buffer_ptr.is_null() && data_type == SL_DATA_SZ {
            let wide_ptr = buffer_ptr as *const u16;
            let len = (buffer_size / 2) as usize;
            let slice = std::slice::from_raw_parts(wide_ptr, len);
            let s = String::from_utf16_lossy(slice);
            info.name = Some(s.trim_end_matches('\0').to_string());
            windows::Win32::Foundation::LocalFree(Some(HLOCAL(buffer_ptr as *mut _)));
        }
        
        let desc_str = "Description\0";
        let desc_wide: Vec<u16> = desc_str.encode_utf16().collect();
        let mut buffer_size: u32 = 0;
        let mut data_type: u32 = 0;
        let mut buffer_ptr: *mut u8 = std::ptr::null_mut();
        
        let result = sl_get_product_sku_info(
            hslc,
            sku_id,
            PCWSTR(desc_wide.as_ptr()),
            &mut data_type,
            &mut buffer_size,
            &mut buffer_ptr,
        );
        
        if result == 0 && !buffer_ptr.is_null() && data_type == SL_DATA_SZ {
            let wide_ptr = buffer_ptr as *const u16;
            let len = (buffer_size / 2) as usize;
            let slice = std::slice::from_raw_parts(wide_ptr, len);
            let s = String::from_utf16_lossy(slice);
            info.description = Some(s.trim_end_matches('\0').to_string());
            windows::Win32::Foundation::LocalFree(Some(HLOCAL(buffer_ptr as *mut _)));
        }
        
        Ok(info)
    }
    
    #[cfg(windows)]
    unsafe fn get_pkey_info_for_sku(
        hmodule: windows::Win32::Foundation::HMODULE,
        hslc: *mut std::ffi::c_void,
        sku_id: &GUID,
    ) -> Result<PKeyInfo, ActiveKmsError> {
        let name = b"SLGetInstalledProductKeyIds\0";
        let ptr = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr()));
        
        let mut info = PKeyInfo::default();
        
        let Some(ptr) = ptr else {
            return Ok(info);
        };
        
        let sl_get_installed_pkey_ids: extern "system" fn(
            *mut std::ffi::c_void,
            *const GUID,
            *mut u32,
            *mut *mut GUID,
        ) -> i32 = std::mem::transmute(ptr);
        
        let mut pkey_count: u32 = 0;
        let mut pkey_ids_ptr: *mut GUID = std::ptr::null_mut();
        
        let result = sl_get_installed_pkey_ids(hslc, sku_id, &mut pkey_count, &mut pkey_ids_ptr);
        
        if result != 0 || pkey_ids_ptr.is_null() || pkey_count == 0 {
            return Ok(info);
        }
        
        let pkey_id = &*pkey_ids_ptr;
        windows::Win32::Foundation::LocalFree(Some(HLOCAL(pkey_ids_ptr as *mut _)));
        
        let name = b"SLGetPKeyInformation\0";
        let Some(ptr) = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr())) else {
            return Ok(info);
        };
        
        let sl_get_pkey_info: extern "system" fn(
            *mut std::ffi::c_void,
            *const GUID,
            PCWSTR,
            *mut u32,
            *mut u32,
            *mut *mut u8,
        ) -> i32 = std::mem::transmute(ptr);
        
        let partial_key_name = "PartialProductKey\0";
        let partial_key_wide: Vec<u16> = partial_key_name.encode_utf16().collect();
        let mut buffer_size: u32 = 0;
        let mut data_type: u32 = 0;
        let mut buffer_ptr: *mut u8 = std::ptr::null_mut();
        
        let result = sl_get_pkey_info(
            hslc,
            pkey_id,
            PCWSTR(partial_key_wide.as_ptr()),
            &mut data_type,
            &mut buffer_size,
            &mut buffer_ptr,
        );
        
        if result == 0 && !buffer_ptr.is_null() && data_type == SL_DATA_SZ {
            let wide_ptr = buffer_ptr as *const u16;
            let len = (buffer_size / 2) as usize;
            let slice = std::slice::from_raw_parts(wide_ptr, len);
            let s = String::from_utf16_lossy(slice);
            info.partial_product_key = Some(s.trim_end_matches('\0').to_string());
            windows::Win32::Foundation::LocalFree(Some(HLOCAL(buffer_ptr as *mut _)));
        }
        
        let channel_name = "Channel\0";
        let channel_wide: Vec<u16> = channel_name.encode_utf16().collect();
        let mut buffer_size: u32 = 0;
        let mut data_type: u32 = 0;
        let mut buffer_ptr: *mut u8 = std::ptr::null_mut();
        
        let result = sl_get_pkey_info(
            hslc,
            pkey_id,
            PCWSTR(channel_wide.as_ptr()),
            &mut data_type,
            &mut buffer_size,
            &mut buffer_ptr,
        );
        
        if result == 0 && !buffer_ptr.is_null() && data_type == SL_DATA_SZ {
            let wide_ptr = buffer_ptr as *const u16;
            let len = (buffer_size / 2) as usize;
            let slice = std::slice::from_raw_parts(wide_ptr, len);
            let s = String::from_utf16_lossy(slice);
            info.channel = Some(s.trim_end_matches('\0').to_string());
            windows::Win32::Foundation::LocalFree(Some(HLOCAL(buffer_ptr as *mut _)));
        }
        
        let pid_name = "DigitalPID2\0";
        let pid_wide: Vec<u16> = pid_name.encode_utf16().collect();
        let mut buffer_size: u32 = 0;
        let mut data_type: u32 = 0;
        let mut buffer_ptr: *mut u8 = std::ptr::null_mut();
        
        let result = sl_get_pkey_info(
            hslc,
            pkey_id,
            PCWSTR(pid_wide.as_ptr()),
            &mut data_type,
            &mut buffer_size,
            &mut buffer_ptr,
        );
        
        if result == 0 && !buffer_ptr.is_null() && data_type == SL_DATA_SZ {
            let wide_ptr = buffer_ptr as *const u16;
            let len = (buffer_size / 2) as usize;
            let slice = std::slice::from_raw_parts(wide_ptr, len);
            let s = String::from_utf16_lossy(slice);
            info.product_id = Some(s.trim_end_matches('\0').to_string());
            windows::Win32::Foundation::LocalFree(Some(HLOCAL(buffer_ptr as *mut _)));
        }
        
        Ok(info)
    }
    
    #[cfg(windows)]
    unsafe fn check_genuine_status(
        hmodule: windows::Win32::Foundation::HMODULE,
        app_id: &GUID,
    ) -> Result<bool, ActiveKmsError> {
        let name = b"SLIsGenuineLocal\0";
        let ptr = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr()))
            .ok_or_else(|| ActivationError::FunctionNotFound("SLIsGenuineLocal".to_string()))?;
        
        let sl_is_genuine_local: extern "system" fn(
            *const GUID,
            *mut u32,
            *mut u32,
        ) -> i32 = std::mem::transmute(ptr);
        
        let mut genuine_state: u32 = 0;
        let result = sl_is_genuine_local(app_id, &mut genuine_state, std::ptr::null_mut());
        
        if result == 0 {
            const SL_GEN_STATE_IS_GENUINE: u32 = 0;
            Ok(genuine_state == SL_GEN_STATE_IS_GENUINE)
        } else {
            Ok(false)
        }
    }
    
    fn check_digital_license() -> Result<bool, ActiveKmsError> {
        #[cfg(windows)]
        {
            Self::check_digital_license_via_registry()
        }
        
        #[cfg(not(windows))]
        {
            Ok(false)
        }
    }
    
    #[cfg(windows)]
    fn check_digital_license_via_registry() -> Result<bool, ActiveKmsError> {
        use windows::Win32::System::Registry::{
            RegOpenKeyExW, RegQueryValueExW, RegCloseKey,
            HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD, REG_VALUE_TYPE,
        };
        
        unsafe {
            let subkey = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SoftwareProtectionPlatform\Activation";
            let subkey_wide: Vec<u16> = format!("{}\0", subkey).encode_utf16().collect();
            
            let mut hkey = windows::Win32::System::Registry::HKEY::default();
            
            let result = RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(subkey_wide.as_ptr()),
                None,
                KEY_READ,
                &mut hkey,
            );
            
            if result.0 != 0 {
                return Ok(false);
            }
            
            let value_name = "ProductActivationResult";
            let value_name_wide: Vec<u16> = format!("{}\0", value_name).encode_utf16().collect();
            
            let mut buffer: u32 = 0;
            let mut buffer_size: u32 = std::mem::size_of::<u32>() as u32;
            let mut data_type: REG_VALUE_TYPE = REG_VALUE_TYPE(0);
            
            let result = RegQueryValueExW(
                hkey,
                PCWSTR(value_name_wide.as_ptr()),
                None,
                Some(&mut data_type),
                Some(&mut buffer as *mut u32 as *mut u8),
                Some(&mut buffer_size),
            );
            
            let _ = RegCloseKey(hkey);
            
            if result.0 == 0 && data_type == REG_DWORD {
                Ok(buffer == 0)
            } else {
                Ok(false)
            }
        }
    }
    

    pub fn get_grace_period_days() -> Result<u32, ActiveKmsError> {
        Self::sl_get_windows_information_dword("Security-SPP-Urt-Phone-Activation-Expiry")
            .map(|v| v / 86400)
    }
    
    pub fn get_product_name() -> Result<String, ActiveKmsError> {
        Self::sl_get_windows_information_string("WindowsProductName")
            .or_else(|_| Self::get_registry_string(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "ProductName"))
    }
    
    pub fn get_edition_id() -> Result<String, ActiveKmsError> {
        Self::get_registry_string(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "EditionID")
    }
    
    pub fn get_current_build() -> Result<u32, ActiveKmsError> {
        let build_str = Self::get_registry_string(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuild")?;
        build_str.parse::<u32>()
            .map_err(|e| ActivationError::invalid_data("CurrentBuild", e.to_string()).into())
    }
    
    pub fn get_friendly_product_name() -> Result<String, ActiveKmsError> {
        let edition_id = Self::get_edition_id()?;
        let build_number = Self::get_current_build().unwrap_or(0);
        
        let is_windows_11 = build_number >= 22000;
        let windows_version = if is_windows_11 { "Windows 11" } else { "Windows 10" };
        
        let edition_name = Self::edition_id_to_chinese(&edition_id);
        
        Ok(format!("{} {}", windows_version, edition_name))
    }
    
    fn edition_id_to_chinese(edition_id: &str) -> String {
        match edition_id {
            "Core" => "家庭版".to_string(),
            "CoreSingleLanguage" => "家庭单语言版".to_string(),
            "CoreCountrySpecific" => "家庭中文版".to_string(),
            "CoreN" => "家庭版 N".to_string(),
            "CoreARM" => "家庭版 ARM".to_string(),
            "CoreARMN" => "家庭版 ARM N".to_string(),
            "Professional" => "专业版".to_string(),
            "ProfessionalN" => "专业版 N".to_string(),
            "ProfessionalWorkstation" => "专业工作站版".to_string(),
            "ProfessionalWorkstationN" => "专业工作站版 N".to_string(),
            "ProfessionalEducation" => "专业教育版".to_string(),
            "ProfessionalEducationN" => "专业教育版 N".to_string(),
            "Education" => "教育版".to_string(),
            "EducationN" => "教育版 N".to_string(),
            "Enterprise" => "企业版".to_string(),
            "EnterpriseN" => "企业版 N".to_string(),
            "EnterpriseS" => "企业 LTSC 版".to_string(),
            "EnterpriseSN" => "企业 LTSC 版 N".to_string(),
            "EnterpriseG" => "企业版 G".to_string(),
            "EnterpriseGN" => "企业版 G N".to_string(),
            "ServerRdsh" => "企业多会话版".to_string(),
            "IoTEnterprise" => "物联网企业版".to_string(),
            "IoTEnterpriseS" => "物联网企业版 LTSC".to_string(),
            "Starter" => "入门版".to_string(),
            "StarterN" => "入门版 N".to_string(),
            "HomeBasic" => "家庭普通版".to_string(),
            "HomeBasicN" => "家庭普通版 N".to_string(),
            "HomePremium" => "家庭高级版".to_string(),
            "HomePremiumN" => "家庭高级版 N".to_string(),
            "Ultimate" => "旗舰版".to_string(),
            "UltimateN" => "旗舰版 N".to_string(),
            _ => {
                if edition_id.starts_with("Professional") {
                    "专业版".to_string()
                } else if edition_id.starts_with("Enterprise") {
                    "企业版".to_string()
                } else if edition_id.starts_with("Education") {
                    "教育版".to_string()
                } else if edition_id.starts_with("Core") {
                    "家庭版".to_string()
                } else {
                    edition_id.to_string()
                }
            }
        }
    }
    
    pub fn get_product_id() -> Result<String, ActiveKmsError> {
        Self::sl_get_windows_information_string("WindowsProductId")
            .or_else(|_| Self::get_registry_string(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "ProductId"))
    }
    
    pub fn get_partial_product_key() -> Result<String, ActiveKmsError> {
        Self::sl_get_windows_information_string("PartialProductKey")
            .or_else(|_| Self::get_partial_key_from_registry())
    }
    
    fn get_registry_string(subkey: &str, value_name: &str) -> Result<String, ActiveKmsError> {
        #[cfg(windows)]
        {
            unsafe {
                let subkey_wide: Vec<u16> = format!("{}\0", subkey).encode_utf16().collect();
                let value_name_wide: Vec<u16> = format!("{}\0", value_name).encode_utf16().collect();
                
                let mut hkey = windows::Win32::System::Registry::HKEY::default();
                
                let result = RegOpenKeyExW(
                    HKEY_LOCAL_MACHINE,
                    PCWSTR(subkey_wide.as_ptr()),
                    None,
                    KEY_READ,
                    &mut hkey,
                );
                
                if result.0 != 0 {
                    return Err(ActivationError::registry_failed(subkey, format!("无法打开注册表项 (错误码: 0x{:08X})", result.0)).into());
                }
                
                let mut buffer_size: u32 = 0;
                let mut data_type: REG_VALUE_TYPE = REG_VALUE_TYPE(0);
                
                let result = RegQueryValueExW(
                    hkey,
                    PCWSTR(value_name_wide.as_ptr()),
                    None,
                    Some(&mut data_type),
                    None,
                    Some(&mut buffer_size),
                );
                
                if result.0 != 0 || data_type != REG_SZ {
                    let _ = RegCloseKey(hkey);
                    return Err(ActivationError::registry_failed(
                        subkey,
                        format!("无法查询值 '{}' (错误码: 0x{:08X})", value_name, result.0)
                    ).into());
                }
                
                let mut buffer: Vec<u16> = vec![0u16; (buffer_size / 2) as usize + 1];
                let result = RegQueryValueExW(
                    hkey,
                    PCWSTR(value_name_wide.as_ptr()),
                    None,
                    None,
                    Some(buffer.as_mut_ptr() as *mut u8),
                    Some(&mut buffer_size),
                );
                
                let _ = RegCloseKey(hkey);
                
                if result.0 != 0 {
                    return Err(ActivationError::registry_failed(
                        subkey,
                        format!("无法读取值 '{}' (错误码: 0x{:08X})", value_name, result.0)
                    ).into());
                }
                
                let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
                let s = String::from_utf16_lossy(&buffer[..len]);
                
                if s.is_empty() {
                    return Err(ActivationError::invalid_data(value_name, "注册表值为空").into());
                }
                
                Ok(s)
            }
        }
        
        #[cfg(not(windows))]
        {
            Err(ActiveKmsError::Other("非 Windows 平台".to_string()))
        }
    }
    
    fn get_partial_key_from_registry() -> Result<String, ActiveKmsError> {
        #[cfg(windows)]
        {
            unsafe {
                let subkey = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\DefaultProductKey2";
                let subkey_wide: Vec<u16> = format!("{}\0", subkey).encode_utf16().collect();
                
                let mut hkey = windows::Win32::System::Registry::HKEY::default();
                
                let result = RegOpenKeyExW(
                    HKEY_LOCAL_MACHINE,
                    PCWSTR(subkey_wide.as_ptr()),
                    None,
                    KEY_READ,
                    &mut hkey,
                );
                
                if result.0 != 0 {
                    return Err(ActivationError::registry_failed(
                        subkey,
                        format!("无法打开注册表项 (错误码: 0x{:08X})", result.0)
                    ).into());
                }
                
                let value_name = "ProductKey";
                let value_name_wide: Vec<u16> = format!("{}\0", value_name).encode_utf16().collect();
                
                let mut buffer_size: u32 = 0;
                let mut data_type: REG_VALUE_TYPE = REG_VALUE_TYPE(0);
                
                let result = RegQueryValueExW(
                    hkey,
                    PCWSTR(value_name_wide.as_ptr()),
                    None,
                    Some(&mut data_type),
                    None,
                    Some(&mut buffer_size),
                );
                
                if result.0 != 0 {
                    let _ = RegCloseKey(hkey);
                    return Err(ActivationError::registry_failed(
                        subkey,
                        format!("无法查询 ProductKey 大小 (错误码: 0x{:08X})", result.0)
                    ).into());
                }
                
                let mut buffer: Vec<u16> = vec![0u16; (buffer_size / 2) as usize + 1];
                let result = RegQueryValueExW(
                    hkey,
                    PCWSTR(value_name_wide.as_ptr()),
                    None,
                    None,
                    Some(buffer.as_mut_ptr() as *mut u8),
                    Some(&mut buffer_size),
                );
                
                let _ = RegCloseKey(hkey);
                
                if result.0 != 0 {
                    return Err(ActivationError::registry_failed(
                        subkey,
                        format!("无法读取 ProductKey (错误码: 0x{:08X})", result.0)
                    ).into());
                }
                
                let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
                let full_key = String::from_utf16_lossy(&buffer[..len]);
                
                let key_parts: Vec<&str> = full_key.split('-').collect();
                if key_parts.is_empty() {
                    return Err(ActivationError::invalid_data("ProductKey", "产品密钥格式无效").into());
                }
                
                let partial_key = key_parts.last().unwrap().to_string();
                if partial_key.len() < 5 {
                    return Err(ActivationError::invalid_data("ProductKey", "部分产品密钥长度不足").into());
                }
                
                Ok(partial_key)
            }
        }
        
        #[cfg(not(windows))]
        {
            Err(ActiveKmsError::Other("非 Windows 平台".to_string()))
        }
    }
    
    fn sl_get_windows_information_dword(name: &str) -> Result<u32, ActiveKmsError> {
        #[cfg(windows)]
        {
            unsafe {
                let slc_name: Vec<u16> = "slc.dll\0".encode_utf16().collect();
                let hmodule = LoadLibraryW(PCWSTR(slc_name.as_ptr()))
                    .map_err(|e| ActivationError::DllLoadFailed(format!("slc.dll: {}", e)))?;
                
                let func_name = b"SLGetWindowsInformationDWORD\0";
                let func_ptr = GetProcAddress(
                    hmodule,
                    windows::core::PCSTR(func_name.as_ptr()),
                ).ok_or_else(|| ActivationError::FunctionNotFound("SLGetWindowsInformationDWORD".to_string()))?;
                
                let func: extern "system" fn(windows::core::PCSTR, *mut u32) -> i32 = 
                    std::mem::transmute(func_ptr);
                
                let name_bytes = format!("{}\0", name);
                let mut value: u32 = 0;
                
                let result = func(windows::core::PCSTR(name_bytes.as_ptr()), &mut value);
                
                if result == 0 {
                    Ok(value)
                } else {
                    Err(ActivationError::api_failed("SLGetWindowsInformationDWORD", result as u32).into())
                }
            }
        }
        
        #[cfg(not(windows))]
        {
            Err(ActiveKmsError::Other("非 Windows 平台".to_string()))
        }
    }
    
    fn sl_get_windows_information_string(name: &str) -> Result<String, ActiveKmsError> {
        #[cfg(windows)]
        {
            unsafe {
                let slc_name: Vec<u16> = "slc.dll\0".encode_utf16().collect();
                let hmodule = LoadLibraryW(PCWSTR(slc_name.as_ptr()))
                    .map_err(|e| ActivationError::DllLoadFailed(format!("slc.dll: {}", e)))?;
                
                let func_name = b"SLGetWindowsInformation\0";
                let func_ptr = GetProcAddress(
                    hmodule,
                    windows::core::PCSTR(func_name.as_ptr()),
                ).ok_or_else(|| ActivationError::FunctionNotFound("SLGetWindowsInformation".to_string()))?;
                
                let func: extern "system" fn(windows::core::PCSTR, *mut *mut i8) -> i32 = 
                    std::mem::transmute(func_ptr);
                
                let name_bytes = format!("{}\0", name);
                let mut value_ptr: *mut i8 = std::ptr::null_mut();
                
                let result = func(windows::core::PCSTR(name_bytes.as_ptr()), &mut value_ptr);
                
                if result == 0 && !value_ptr.is_null() {
                    let cstr = std::ffi::CStr::from_ptr(value_ptr);
                    let s = cstr.to_string_lossy().to_string();
                    let _ = windows::Win32::Foundation::LocalFree(Some(HLOCAL(value_ptr as *mut _)));
                    Ok(s)
                } else {
                    Err(ActivationError::api_failed("SLGetWindowsInformation", result as u32).into())
                }
            }
        }
        
        #[cfg(not(windows))]
        {
            Err(ActiveKmsError::Other("非 Windows 平台".to_string()))
        }
    }
    
    pub fn check_is_activated() -> bool {
        Self::get_activation_status()
            .map(|info| info.status.is_activated())
            .unwrap_or(false)
    }
}

#[repr(C)]
struct SL_LICENSING_STATUS {
    sku_id: GUID,
    e_status: u32,
    dw_grace_time: u32,
    dw_total_grace_days: u32,
    hr_reason: i32,
    qw_validity_expiration: u64,
}

const SL_LICENSING_STATUS_UNLICENSED: u32 = 0;
const SL_LICENSING_STATUS_LICENSED: u32 = 1;
const SL_LICENSING_STATUS_IN_GRACE_PERIOD: u32 = 2;
const SL_LICENSING_STATUS_NOTIFICATION: u32 = 3;
const SL_LICENSING_STATUS_LAST: u32 = 4;

const SL_DATA_SZ: u32 = 1;

#[derive(Debug, Clone)]
pub struct OfficeActivationInfo {
    pub status: ActivationStatus,
    pub product_name: Option<String>,
    pub product_id: Option<String>,
    pub partial_product_key: Option<String>,
    pub activation_type: Option<ActivationType>,
    pub channel: Option<String>,
    pub description: Option<String>,
    pub sku_id: Option<String>,
    pub version: Option<String>,
}

impl Default for OfficeActivationInfo {
    fn default() -> Self {
        Self {
            status: ActivationStatus::Unknown("未初始化".to_string()),
            product_name: None,
            product_id: None,
            partial_product_key: None,
            activation_type: None,
            channel: None,
            description: None,
            sku_id: None,
            version: None,
        }
    }
}

impl OfficeActivationInfo {
    pub fn is_activated(&self) -> bool {
        self.status.is_activated()
    }
    
    pub fn format_summary(&self) -> String {
        let mut lines = vec![];
        lines.push(format!("激活状态: {}", self.status.to_chinese()));
        
        if let Some(ref name) = self.product_name {
            lines.push(format!("产品名称: {}", name));
        }
        
        if let Some(ref version) = self.version {
            lines.push(format!("版本: {}", version));
        }
        
        if let Some(ref id) = self.product_id {
            lines.push(format!("产品ID: {}", id));
        }
        
        if let Some(ref key) = self.partial_product_key {
            lines.push(format!("部分产品密钥: *****-{}", key));
        }
        
        if let Some(ref activation_type) = self.activation_type {
            lines.push(format!("激活类型: {}", activation_type.to_chinese()));
        }
        
        if let Some(ref channel) = self.channel {
            lines.push(format!("通道: {}", channel));
        }
        
        lines.join("\n")
    }
}

impl ActivationManager {
    pub fn get_office_activation_status() -> Result<Vec<OfficeActivationInfo>, ActiveKmsError> {
        #[cfg(windows)]
        {
            let mut results = Vec::new();
            
            let office_versions = [
                ("2016/2019/2021", OFFICE_APP_ID_2016),
                ("2013", OFFICE_APP_ID_2013),
                ("2010", OFFICE_APP_ID_2010),
            ];
            
            for (version, app_id_str) in office_versions {
                if let Ok(info) = Self::get_office_version_activation_status(version, app_id_str) {
                    if !info.is_empty() {
                        results.extend(info);
                    }
                }
            }
            
            Ok(results)
        }
        
        #[cfg(not(windows))]
        {
            Err(ActiveKmsError::Other("非 Windows 平台".to_string()))
        }
    }
    
    #[cfg(windows)]
    fn get_office_version_activation_status(
        version: &str,
        app_id_str: &str,
    ) -> Result<Vec<OfficeActivationInfo>, ActiveKmsError> {
        unsafe {
            let dll_names = ["slc.dll", "slcext.dll"];
            let mut hmodule = None;
            
            for dll_name in &dll_names {
                let dll_name_wide: Vec<u16> = format!("{}\0", dll_name).encode_utf16().collect();
                if let Ok(handle) = LoadLibraryW(PCWSTR(dll_name_wide.as_ptr())) {
                    hmodule = Some(handle);
                    break;
                }
            }
            
            let hmodule = hmodule.ok_or_else(|| ActivationError::DllLoadFailed("slc.dll 或 slcext.dll".to_string()))?;
            
            let mut hslc: *mut std::ffi::c_void = std::ptr::null_mut();
            let sl_open = Self::get_sl_open_fn(hmodule)?;
            let sl_close = Self::get_sl_close_fn(hmodule)?;
            
            let result = sl_open(&mut hslc);
            if result != 0 {
                return Err(ActivationError::api_failed("SLOpen", result as u32).into());
            }
            
            let app_id = GUID::try_from(app_id_str)
                .map_err(|e| ActivationError::invalid_data("Office App ID", e.to_string()))?;
            
            let sku_ids = Self::get_sku_ids(hmodule, hslc, &app_id).unwrap_or_default();
            
            let mut office_products = Vec::new();
            
            for sku_id in sku_ids {
                let mut info = OfficeActivationInfo::default();
                info.version = Some(version.to_string());
                
                let (status, _) = Self::query_license_status_for_sku_single(hmodule, hslc, &sku_id)?;
                info.status = status;
                info.sku_id = Some(format!("{:?}", sku_id));
                
                if let Ok(sku_info) = Self::get_product_sku_info(hmodule, hslc, &sku_id) {
                    info.product_name = sku_info.name;
                    info.description = sku_info.description.clone();
                    info.activation_type = Some(ActivationType::from_channel_and_description(
                        None,
                        sku_info.description.as_deref(),
                    ));
                }
                
                if let Ok(pkey_info) = Self::get_pkey_info_for_sku(hmodule, hslc, &sku_id) {
                    info.partial_product_key = pkey_info.partial_product_key;
                    info.channel = pkey_info.channel.clone();
                    info.product_id = pkey_info.product_id;
                    
                    if info.activation_type.is_none() {
                        info.activation_type = Some(ActivationType::from_channel_and_description(
                            pkey_info.channel.as_deref(),
                            None,
                        ));
                    }
                }
                
                office_products.push(info);
            }
            
            sl_close(hslc);
            
            Ok(office_products)
        }
    }
    
    #[cfg(windows)]
    unsafe fn query_license_status_for_sku_single(
        hmodule: windows::Win32::Foundation::HMODULE,
        hslc: *mut std::ffi::c_void,
        sku_id: &GUID,
    ) -> Result<(ActivationStatus, GUID), ActiveKmsError> {
        let name = b"SLGetLicensingStatusInformation\0";
        let ptr = GetProcAddress(hmodule, windows::core::PCSTR(name.as_ptr()))
            .ok_or_else(|| ActivationError::FunctionNotFound("SLGetLicensingStatusInformation".to_string()))?;
        
        let sl_get_licensing_status: extern "system" fn(
            *mut std::ffi::c_void,
            *const GUID,
            *const GUID,
            PCWSTR,
            *mut u32,
            *mut *mut SL_LICENSING_STATUS
        ) -> i32 = std::mem::transmute(ptr);
        
        let mut status_count: u32 = 0;
        let mut status_ptr: *mut SL_LICENSING_STATUS = std::ptr::null_mut();
        
        let result = sl_get_licensing_status(
            hslc,
            std::ptr::null(),
            sku_id,
            PCWSTR::null(),
            &mut status_count,
            &mut status_ptr
        );
        
        if result == 0 && !status_ptr.is_null() && status_count > 0 {
            let status = &*status_ptr;
            let activation_status = Self::parse_licensing_status(status);
            
            windows::Win32::Foundation::LocalFree(Some(HLOCAL(status_ptr as *mut _)));
            
            Ok((activation_status, *sku_id))
        } else {
            Ok((ActivationStatus::Unknown(format!("获取许可状态失败 (错误码: 0x{:08X})", result)), GUID::zeroed()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_activation_status() {
        let info = ActivationManager::get_activation_status().unwrap();
        println!("========== Windows 激活状态信息 ==========");
        println!("{}", info.format_summary());
        
        println!("\n--- 原始数据 ---");
        println!("激活状态: {}", info.status.to_chinese());
        
        if let Some(name) = &info.product_name {
            println!("原始产品名称: {}", name);
        }
        
        if let Some(id) = &info.product_id {
            println!("产品ID: {}", id);
        }
        
        if let Some(key) = &info.partial_product_key {
            println!("部分产品密钥: *****-{}", key);
        }
        
        if let Some(ref activation_type) = info.activation_type {
            println!("激活类型: {}", activation_type.to_chinese());
        }
        
        if let Some(ref channel) = info.channel {
            println!("通道: {}", channel);
        }
        
        if let Some(ref description) = info.description {
            println!("描述: {}", description);
        }
        
        if let Some(is_genuine) = info.is_genuine {
            println!("正版验证: {}", if is_genuine { "是" } else { "否" });
        }
        
        if let Some(ref sku_id) = info.sku_id {
            println!("SKU ID: {}", sku_id);
        }
        
        println!("==========================================");
    }
    
    #[test]
    fn test_check_is_activated() {
        let is_activated = ActivationManager::check_is_activated();
        println!("系统是否已激活: {}", is_activated);
    }
    
    #[test]
    fn test_office_activation_status() {
        match ActivationManager::get_office_activation_status() {
            Ok(office_products) => {
                println!("========== Office 激活状态信息 ==========");
                if office_products.is_empty() {
                    println!("未检测到已安装的 Office 产品");
                } else {
                    for info in office_products {
                        println!("\n{}", info.format_summary());
                        println!("----------------------------------------");
                    }
                }
                println!("==========================================");
            }
            Err(e) => {
                println!("获取 Office 激活状态失败: {}", e);
            }
        }
    }
    
    #[test]
    fn test_activation_type_from_description() {
        assert_eq!(
            ActivationType::from_description("Windows(R) Operating System, RETAIL channel"),
            ActivationType::Retail
        );
        assert_eq!(
            ActivationType::from_description("Windows(R) Operating System, OEM channel"),
            ActivationType::OEM
        );
        assert_eq!(
            ActivationType::from_description("Windows(R) Operating System, VOLUME_KMSCLIENT channel"),
            ActivationType::VolumeKMSClient
        );
        assert_eq!(
            ActivationType::from_description("Windows(R) Operating System, VOLUME_KMS channel"),
            ActivationType::VolumeKMSHost
        );
    }
}
