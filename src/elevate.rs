#[cfg(windows)]
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND},
        Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
        UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
        UI::WindowsAndMessaging::SW_SHOW,
    },
};

use crate::error::{PermissionError, ActiveKmsError};

#[cfg(windows)]
#[allow(clippy::cast_possible_truncation)]
pub fn is_elevated() -> bool {
    unsafe {
        let mut token_handle = HANDLE::default();
        
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token_handle).is_err() {
            return false;
        }
        
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut returned_length = 0u32;
        
        let result = GetTokenInformation(
            token_handle,
            TokenElevation,
            Some(std::ptr::addr_of_mut!(elevation).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &raw mut returned_length,
        );
        
        let _ = CloseHandle(token_handle);
        
        result.map(|()| elevation.TokenIsElevated != 0).unwrap_or(false)
    }
}

#[cfg(windows)]
#[allow(clippy::cast_possible_truncation)]
pub fn run_as_admin() -> Result<(), ActiveKmsError> {
    unsafe {
        let exe_path = std::env::current_exe()
            .map_err(|e| ActiveKmsError::Permission(PermissionError::PathError(e.to_string())))?;
        
        let exe_path_wide: Vec<u16> = exe_path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        
        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        
        let args: Vec<u16> = std::env::args()
            .skip(1)
            .collect::<Vec<_>>()
            .join(" ")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        
        let mut sei = std::mem::zeroed::<SHELLEXECUTEINFOW>();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS;
        sei.hwnd = HWND::default();
        sei.lpVerb = PCWSTR(verb.as_ptr());
        sei.lpFile = PCWSTR(exe_path_wide.as_ptr());
        sei.lpParameters = if args.len() > 1 {
            PCWSTR(args.as_ptr())
        } else {
            PCWSTR::null()
        };
        sei.lpDirectory = PCWSTR::null();
        sei.nShow = SW_SHOW.0;
        
        ShellExecuteExW(&raw mut sei)
            .map_err(|e| ActiveKmsError::Permission(PermissionError::ElevationFailed(e.to_string())))?;
        
        if !sei.hProcess.is_invalid() {
            let _ = CloseHandle(sei.hProcess);
        }
        
        Ok(())
    }
}

#[cfg(windows)]
pub fn ensure_elevated() -> Result<(), ActiveKmsError> {
    if is_elevated() {
        return Ok(());
    }
    
    Err(ActiveKmsError::Permission(PermissionError::RequiresElevation))
}

#[cfg(not(windows))]
pub fn is_elevated() -> bool {
    true
}

#[cfg(not(windows))]
pub fn ensure_elevated() -> Result<(), ActiveKmsError> {
    Ok(())
}
