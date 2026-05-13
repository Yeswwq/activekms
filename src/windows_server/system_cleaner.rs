use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::Instant;

use crate::console::{AppEvent, LogHelper};
use crate::error::ActiveKmsError;
use crate::utils::winapi::EventLogCleaner;

#[cfg(windows)]
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::ERROR_DIR_NOT_EMPTY,
        Storage::FileSystem::{
            DeleteFileW, FindClose, FindFirstFileW, FindNextFileW, RemoveDirectoryW,
            FILE_ATTRIBUTE_DIRECTORY, WIN32_FIND_DATAW,
        },
        UI::Shell::SHEmptyRecycleBinW,
    },
};

pub struct SystemCleaner;

impl SystemCleaner {
    pub fn new() -> Self {
        Self
    }

    pub fn clear_event_logs(&self, sender: &Sender<AppEvent>) -> Result<(usize, usize), ActiveKmsError> {
        LogHelper::info(sender, "正在清理事件查看器日志...");
        
        let start = Instant::now();
        let (cleared, failed) = EventLogCleaner::clear_all_logs()?;
        let elapsed = start.elapsed();
        
        LogHelper::success(sender, format!(
            "事件日志清理完成 共{}个 清理{}个 跳过{}个 耗时:{}ms",
            cleared + failed, cleared, failed, elapsed.as_millis()
        ));
        
        Ok((cleared, failed))
    }

    pub fn clear_temp_files(&self, sender: &Sender<AppEvent>) -> Result<(usize, usize), ActiveKmsError> {
        LogHelper::info(sender, "正在清理临时文件...");
        
        let start = Instant::now();
        let (cleared, failed) = self.clear_temp_files_internal()?;
        let elapsed = start.elapsed();
        
        LogHelper::success(sender, format!(
            "临时文件清理完成 清理{}个 跳过{}个 耗时:{}ms",
            cleared, failed, elapsed.as_millis()
        ));
        
        Ok((cleared, failed))
    }

    pub fn clear_recycle_bin(&self, sender: &Sender<AppEvent>) -> Result<(), ActiveKmsError> {
        LogHelper::info(sender, "正在清空回收站...");
        
        let start = Instant::now();
        self.clear_recycle_bin_internal()?;
        let elapsed = start.elapsed();
        
        LogHelper::success(sender, format!("回收站已清空 耗时:{}ms", elapsed.as_millis()));
        
        Ok(())
    }

    #[cfg(windows)]
    fn clear_temp_files_internal(&self) -> Result<(usize, usize), ActiveKmsError> {
        let temp_paths = [
            std::env::temp_dir(),
            std::path::PathBuf::from("C:\\Windows\\Temp"),
        ];
        
        let mut cleared = 0usize;
        let mut failed = 0usize;
        
        for temp_path in &temp_paths {
            if temp_path.exists() {
                let (c, f) = self.delete_directory_contents(temp_path)?;
                cleared += c;
                failed += f;
            }
        }
        
        Ok((cleared, failed))
    }

    #[cfg(not(windows))]
    fn clear_temp_files_internal(&self) -> Result<(usize, usize), ActiveKmsError> {
        Ok((0, 0))
    }

    #[cfg(windows)]
    fn delete_directory_contents(&self, path: &Path) -> Result<(usize, usize), ActiveKmsError> {
        let mut cleared = 0usize;
        let mut failed = 0usize;
        
        let search_path = path.join("*");
        let search_path_wide: Vec<u16> = OsStr::new(&search_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        
        unsafe {
            let mut find_data = WIN32_FIND_DATAW::default();
            let find_handle = FindFirstFileW(PCWSTR(search_path_wide.as_ptr()), &mut find_data)
                .map_err(|_| ActiveKmsError::from("查找文件失败"))?;
            
            if find_handle.is_invalid() {
                return Ok((0, 0));
            }
            
            loop {
                let file_name = String::from_utf16_lossy(
                    &find_data.cFileName[..find_data.cFileName.iter().position(|&c| c == 0).unwrap_or(260)]
                );
                
                if file_name != "." && file_name != ".." {
                    let file_path = path.join(&file_name);
                    let file_path_wide: Vec<u16> = OsStr::new(&file_path)
                        .encode_wide()
                        .chain(std::iter::once(0))
                        .collect();
                    
                    let is_dir = find_data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                    
                    if is_dir {
                        let (c, f) = self.delete_directory_contents(&file_path)?;
                        cleared += c;
                        failed += f;
                        
                        match RemoveDirectoryW(PCWSTR(file_path_wide.as_ptr())) {
                            Ok(_) => cleared += 1,
                            Err(e) => {
                                if e.code() != ERROR_DIR_NOT_EMPTY.into() {
                                    failed += 1;
                                }
                            }
                        }
                    } else {
                        if DeleteFileW(PCWSTR(file_path_wide.as_ptr())).is_ok() {
                            cleared += 1;
                        } else {
                            failed += 1;
                        }
                    }
                }
                
                if FindNextFileW(find_handle, &mut find_data).is_err() {
                    break;
                }
            }
            
            let _ = FindClose(find_handle);
        }
        
        Ok((cleared, failed))
    }

    #[cfg(not(windows))]
    fn delete_directory_contents(&self, _path: &Path) -> Result<(usize, usize), ActiveKmsError> {
        Ok((0, 0))
    }

    #[cfg(windows)]
    fn clear_recycle_bin_internal(&self) -> Result<(), ActiveKmsError> {
        unsafe {
            let result = SHEmptyRecycleBinW(
                None,
                PCWSTR::null(),
                0x00000001 | 0x00000002 | 0x00000004,
            );
            
            if let Err(e) = result {
                let code = e.code().0;
                if code != -2147418113i32 {
                    return Err(ActiveKmsError::from(format!("清空回收站失败: {}", e)));
                }
            }
            
            Ok(())
        }
    }

    #[cfg(not(windows))]
    fn clear_recycle_bin_internal(&self) -> Result<(), ActiveKmsError> {
        Ok(())
    }
}

impl Default for SystemCleaner {
    fn default() -> Self {
        Self::new()
    }
}