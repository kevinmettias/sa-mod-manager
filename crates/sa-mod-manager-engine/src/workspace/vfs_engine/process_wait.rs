//! Waiting on a launched process and reading its exit code through kernel32.

use super::AppError;

pub(super) const SYNCHRONIZE: u32 = 0x0010_0000;

pub(super) const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x0000_1000;

pub(super) fn wait_for_process(pid: u32, timeout_ms: u32) -> Result<u32, AppError>
{
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn WaitForSingleObject(handle: *mut c_void, millis: u32) -> u32;
        fn GetExitCodeProcess(handle: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    // SAFETY: pid names the process the caller launched; OpenProcess validates the access mask and returns null on failure, which is checked before use.
    let handle = unsafe {
        OpenProcess(
            SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if handle.is_null()
    {
        return Err(AppError::Tool(format!(
            "could not open the launched process {pid}: {}",
            std::io::Error::last_os_error()
        )));
    }
    // SAFETY: handle is the non-null process handle opened above and owned here; waiting does not free or alias it.
    let waited = unsafe { WaitForSingleObject(handle, timeout_ms) };
    if waited != 0
    {
        // SAFETY: handle is the non-null handle owned only by this scope and is closed exactly once before the error return.
        unsafe
        {
            CloseHandle(handle);
        }
        return Err(AppError::Tool(format!(
            "the launched process {pid} did not exit (wait result {waited})"
        )));
    }
    let mut exit_code = 0u32;
    // SAFETY: handle is still the open handle owned by this scope; `exit_code` is a live u32 out-parameter.
    let read = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
    // SAFETY: handle is the non-null handle owned only by this scope and is closed exactly once before returning.
    unsafe
    {
        CloseHandle(handle);
    }
    if read == 0
    {
        return Err(AppError::Tool(
            "could not read the launched process exit code".to_string(),
        ));
    }
    return Ok(exit_code);
}
