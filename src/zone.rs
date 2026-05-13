#[cfg(windows)]
use windows::Win32::Storage::FileSystem::DeleteFileW;
#[cfg(windows)]
use windows::core::PCWSTR;

#[cfg(windows)]
pub fn remove_zone_identifier(file_path: &std::path::Path) -> bool {
    let zone_stream = format!("{}:Zone.Identifier", file_path.to_string_lossy());
    let wide: Vec<u16> = zone_stream.encode_utf16().chain(std::iter::once(0)).collect();
    
    unsafe {
        DeleteFileW(PCWSTR(wide.as_ptr())).is_ok()
    }
}

#[cfg(not(windows))]
pub fn remove_zone_identifier(_file_path: &std::path::Path) -> bool {
    true
}

#[cfg(windows)]
pub fn remove_self_zone_identifier() -> bool {
    if let Ok(exe_path) = std::env::current_exe() {
        remove_zone_identifier(&exe_path)
    } else {
        false
    }
}

#[cfg(not(windows))]
pub fn remove_self_zone_identifier() -> bool {
    true
}
