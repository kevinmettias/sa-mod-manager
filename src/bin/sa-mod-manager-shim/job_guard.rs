//! A kill-on-close job object, so a launched game ends when the shim does.

use std::ptr::{null, null_mut};
use super::{Handle, JobExtendedLimitInformation, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, PROCESS_SET_QUOTA, PROCESS_TERMINATE};
use super::win32::{AssignProcessToJobObject, CloseHandle, CreateJobObjectW, OpenProcess, SetInformationJobObject};

pub(super) struct JobGuard
{
    pub(super) handle: Handle,
}

impl JobGuard
{
    pub(super) fn new() -> Result<Self, ()>
    {
        let handle = unsafe { CreateJobObjectW(null_mut(), null()) };
        if handle.is_null()
        {
            return Err(());
        }
        let mut information: JobExtendedLimitInformation = unsafe { std::mem::zeroed() };
        information.basic_limit_information.limit_flags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = unsafe {
            SetInformationJobObject(
                handle,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                (&mut information as *mut JobExtendedLimitInformation).cast(),
                std::mem::size_of::<JobExtendedLimitInformation>() as u32,
            )
        };
        if ok == 0
        {
            unsafe { CloseHandle(handle) };
            return Err(());
        }
        return Ok(Self { handle });
    }

    pub(super) fn assign(&self, process_id: u32)
    {
        let process = unsafe {
            OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, process_id)
        };
        if process.is_null()
        {
            return;
        }
        unsafe {
            AssignProcessToJobObject(self.handle, process);
            CloseHandle(process);
        }
    }
}

impl Drop for JobGuard
{
    fn drop(&mut self)
    {
        unsafe { CloseHandle(self.handle) };
    }
}
