use std::io;
use std::mem::MaybeUninit;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, SetInformationJobObject,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};

pub struct JobObject {
    handle: HANDLE,
}

impl JobObject {
    pub fn new() -> io::Result<Self> {
        unsafe {
            let handle = CreateJobObjectW(None, PCWSTR::null())?;
            
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = MaybeUninit::zeroed().assume_init();
            
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
            
            let info_size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
            
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                info_size,
            )?;
            
            Ok(Self { handle })
        }
    }
    
    pub fn assign_current_process(&self) -> io::Result<()> {
        unsafe {
            let current_process = GetCurrentProcess();
            AssignProcessToJobObject(self.handle, current_process)?;
            Ok(())
        }
    }
    
    pub fn assign_process_by_id(&self, process_id: u32) -> io::Result<()> {
        unsafe {
            let process = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, process_id)?;
            if process.is_invalid() {
                return Err(io::Error::new(io::ErrorKind::Other, "无法打开进程"));
            }
            AssignProcessToJobObject(self.handle, process)?;
            let _ = CloseHandle(process);
            Ok(())
        }
    }
    
    pub fn is_valid(&self) -> bool {
        !self.handle.is_invalid()
    }
}

impl Drop for JobObject {
    fn drop(&mut self) {
        if !self.handle.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

unsafe impl Send for JobObject {}
unsafe impl Sync for JobObject {}
