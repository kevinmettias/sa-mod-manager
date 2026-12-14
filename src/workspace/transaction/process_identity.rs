//! Win32 process liveness, creation-time identity, and identity-checked termination of a launched game.

/// A FILETIME splits into two 32-bit halves.
pub(super) const U32_BITS: u32 = 32;

pub(super) const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x0000_1000;

pub(super) const STILL_ACTIVE: u32 = 259;

#[cfg(windows)]
pub(crate) fn is_process_alive(pid: u32) -> bool
{
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(handle: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    // SAFETY: pid names a process the caller identified; OpenProcess validates the access mask and returns null on failure, which is checked before use.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null()
    {
        return false;
    }
    let mut code = 0u32;
    // SAFETY: handle is the non-null process handle just opened and owned here; `&mut code` is a live u32 released by CloseHandle below.
    let read = unsafe { GetExitCodeProcess(handle, &mut code) };
    // SAFETY: handle is the non-null process handle opened above, owned only by this scope; closing it once here is its contract.
    unsafe
    {
        CloseHandle(handle);
    }
    return read != 0 && code == STILL_ACTIVE;
}

#[cfg(not(windows))]
pub(crate) fn is_process_alive(_pid: u32) -> bool
{
    return false;
}

/// The process creation timestamp identity (Windows), used with the PID so a
/// recycled PID is not mistaken for the launched game.
#[cfg(windows)]
pub(crate) fn process_start_ticks(pid: u32) -> Option<u64>
{
    use std::ffi::c_void;

    // the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
    #[repr(C)]
    struct FileTime
    {
        low: u32,
        high: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetProcessTimes(
            process: *mut c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    // SAFETY: pid names a process the caller identified; OpenProcess validates the access mask and returns null on failure, which is checked before use.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null()
    {
        return None;
    }
    let mut creation = FileTime { low: 0, high: 0 };
    // SAFETY: handle is the non-null process handle owned by this scope; all four FileTime out-pointers are live stack values, and the handle is closed below.
    let ok = unsafe {
        let mut exit = FileTime { low: 0, high: 0 };
        let mut kernel = FileTime { low: 0, high: 0 };
        let mut user = FileTime { low: 0, high: 0 };
        GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user)
    };
    // SAFETY: handle is the non-null process handle opened above, owned only by this scope; closing it once here is its contract.
    unsafe
    {
        CloseHandle(handle);
    }
    if ok == 0
    {
        return None;
    }
    return Some((u64::from(creation.high) << U32_BITS) | u64::from(creation.low));
}

#[cfg(not(windows))]
pub(crate) fn process_start_ticks(_pid: u32) -> Option<u64>
{
    return None;
}

/// Alive *and* still the same process when a creation timestamp was recorded.
pub(crate) fn is_process_alive_with_identity(pid: u32, start_ticks: Option<u64>) -> bool
{
    if !is_process_alive(pid)
    {
        return false;
    }
    return match start_ticks
    {
        Some(expected) => process_start_ticks(pid) == Some(expected),
        None => true,
    };
}

pub(super) const PROCESS_TERMINATE: u32 = 0x0001;

/// Terminate a launched game only when its identity still matches. Used when a
/// session cannot record process ownership and continuing would leave an
/// untracked game writing save files.
#[cfg(windows)]
pub(crate) fn try_terminate_process(pid: u32, start_ticks: Option<u64>) -> bool
{
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    if !is_process_alive_with_identity(pid, start_ticks)
    {
        return false;
    }
    // SAFETY: pid was checked against a live process with matching start ticks; OpenProcess validates the access mask and returns null on failure, which is checked.
    let handle = unsafe {
        OpenProcess(
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if handle.is_null()
    {
        return false;
    }
    // SAFETY: handle is a non-null handle for the verified process, owned only by this scope, and the termination request needs no caller memory.
    let ok = unsafe { TerminateProcess(handle, 1) };
    // SAFETY: handle is the non-null process handle opened above, owned only by this scope; closing it once here is its contract.
    unsafe
    {
        CloseHandle(handle);
    }
    return ok != 0;
}

#[cfg(not(windows))]
pub(crate) fn try_terminate_process(_pid: u32, _start_ticks: Option<u64>) -> bool
{
    return false;
}
