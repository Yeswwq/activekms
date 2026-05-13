use windows::core::GUID;
use windows::Win32::NetworkManagement::WiFi::{WlanSetProfile, DOT11_AUTH_ALGORITHM, DOT11_CIPHER_ALGORITHM};

use super::{WlanHandle, WlanError, WifiConfig};

const WLAN_PROFILE_USER: u32 = 0x00000002;

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
     .replace('<', "&lt;")
     .replace('>', "&gt;")
     .replace('"', "&quot;")
     .replace('\'', "&apos;")
}

pub fn auth_algorithm_to_string(auth: DOT11_AUTH_ALGORITHM) -> &'static str {
    match auth.0 {
        1 => "open",
        2 => "shared",
        3 => "WPA",
        4 => "WPAPSK",
        5 => "WPA_NONE",
        6 => "WPA2",
        7 => "WPA2PSK",
        8 => "WPA3",
        9 => "WPA3SAE",
        10 => "OWE",
        11 => "WPA3_ENT",
        v if v < 0 => "IHV",
        _ => "WPA2PSK",
    }
}

pub fn cipher_algorithm_to_string(cipher: DOT11_CIPHER_ALGORITHM) -> &'static str {
    match cipher.0 {
        0 => "none",
        1 => "WEP40",
        2 => "TKIP",
        4 => "AES",
        5 => "WEP104",
        6 => "BIP",
        8 => "GCMP",
        9 => "GCMP_256",
        10 => "CCMP_256",
        11 => "BIP_GMAC_128",
        12 => "BIP_GMAC_256",
        13 => "BIP_CMAC_256",
        256 => "RSN_USE_GROUP",
        257 => "WEP",
        v if v < 0 => "IHV",
        _ => "AES",
    }
}

pub fn create_profile_xml_with_algorithm(
    config: &WifiConfig,
    auth_algorithm: DOT11_AUTH_ALGORITHM,
    cipher_algorithm: DOT11_CIPHER_ALGORITHM,
) -> String {
    let ssid = escape_xml(&config.ssid);
    let password = escape_xml(&config.password);
    let auth_str = auth_algorithm_to_string(auth_algorithm);
    let cipher_str = cipher_algorithm_to_string(cipher_algorithm);
    
    let has_password = !config.password.is_empty() && config.password.len() >= 8;
    
    let security_config = if has_password {
        format!(
            r#"<security>
            <authEncryption>
                <authentication>{}</authentication>
                <encryption>{}</encryption>
                <useOneX>false</useOneX>
            </authEncryption>
            <sharedKey>
                <keyType>passPhrase</keyType>
                <protected>false</protected>
                <keyMaterial>{}</keyMaterial>
            </sharedKey>
        </security>"#,
            auth_str, cipher_str, password
        )
    } else {
        format!(
            r#"<security>
            <authEncryption>
                <authentication>{}</authentication>
                <encryption>{}</encryption>
                <useOneX>false</useOneX>
            </authEncryption>
        </security>"#,
            auth_str, cipher_str
        )
    };
    
    format!(
        r#"<?xml version="1.0"?>
<WLANProfile xmlns="http://www.microsoft.com/networking/WLAN/profile/v1">
    <name>{}</name>
    <SSIDConfig>
        <SSID>
            <name>{}</name>
        </SSID>
    </SSIDConfig>
    <connectionType>ESS</connectionType>
    <connectionMode>auto</connectionMode>
    <MSM>
        {}
    </MSM>
</WLANProfile>"#,
        ssid, ssid, security_config
    )
}

pub fn set_profile(
    handle: &WlanHandle,
    interface_guid: &GUID,
    profile_xml: &str,
) -> Result<u32, WlanError> {
    let profile_xml_wide: Vec<u16> = profile_xml
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut reason_code: u32 = 0;

    unsafe {
        let result = WlanSetProfile(
            handle.handle(),
            interface_guid,
            WLAN_PROFILE_USER,
            windows::core::PCWSTR(profile_xml_wide.as_ptr()),
            windows::core::PCWSTR::null(),
            true,
            None,
            &mut reason_code,
        );
        
        if result != 0 {
            return Err(WlanError::with_reason(result, "设置WiFi配置文件失败", Some(reason_code)));
        }
    }

    Ok(reason_code)
}
