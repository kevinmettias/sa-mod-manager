//! The free-space preflight for an isolated build.

use super::Path;

pub(super) const RESERVE: u64 = 256 * 1024 * 1024;

/// Bytes still needed before an isolated build is allowed to start. A copy
/// needs the base install's size; a supported block clone needs almost nothing,
/// but a small reserve keeps room for the staging manifest and logs. A
/// `None` means the volume cannot be inspected (the build proceeds and the OS
/// reports a real failure).
pub(super) fn disk_space_shortfall(required: u64, available: u64) -> Option<(u64, u64)>
{
    let needed = required.saturating_add(RESERVE);
    return (available < needed).then_some((needed, available));
}

#[cfg(windows)]
pub(super) fn free_space_bytes(path: &Path) -> Option<u64>
{
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            available: *mut u64,
            total: *mut u64,
            total_free: *mut u64,
        ) -> i32;
    }

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    let mut available = 0u64;
    // SAFETY: the path is NUL-terminated and the three output pointers reference
    // live u64 values for the duration of the call.
    let ok = unsafe {
        let mut total = 0u64;
        let mut total_free = 0u64;
        GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut total_free)
    };
    if ok == 0
    {
        return None;
    }
    return Some(available);
}

#[cfg(not(windows))]
pub(super) fn free_space_bytes(_path: &Path) -> Option<u64>
{
    return None;
}
