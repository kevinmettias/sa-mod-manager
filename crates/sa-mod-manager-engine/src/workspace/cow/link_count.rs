//! A file's hardlink count, read through the Win32 file information call.

use super::{Path, fs};

#[cfg(windows)]
// the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
#[repr(C)]
pub(super) struct ByHandleFileInformation
{
    pub(super) file_attributes: u32,
    pub(super) creation_time_low: u32,
    pub(super) creation_time_high: u32,
    pub(super) last_access_time_low: u32,
    pub(super) last_access_time_high: u32,
    pub(super) last_write_time_low: u32,
    pub(super) last_write_time_high: u32,
    pub(super) volume_serial_number: u32,
    pub(super) file_size_high: u32,
    pub(super) file_size_low: u32,
    pub(super) number_of_links: u32,
    pub(super) file_index_high: u32,
    pub(super) file_index_low: u32,
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system"
{
    fn GetFileInformationByHandle(
        file: *mut std::ffi::c_void,
        information: *mut ByHandleFileInformation,
    ) -> i32;
}

/// Link count via `GetFileInformationByHandle`; the stable Rust metadata API
/// does not expose it. `None` when the handle cannot be opened.
#[cfg(windows)]
pub(crate) fn link_count(path: &Path) -> Option<u64>
{
    use std::os::windows::io::AsRawHandle;
    // SAFETY: ByHandleFileInformation is a plain Win32 struct of integers; an all-zero value is valid, and the kernel fills it before it is read.
    let mut information: ByHandleFileInformation = unsafe { std::mem::zeroed() };
    // SAFETY: file.as_raw_handle() is a valid open handle owned by `file` for the whole call; `information` is a live, correctly sized, exclusively borrowed out-parameter.
    let ok = unsafe {
        let file = fs::File::open(path).ok()?;
        GetFileInformationByHandle(file.as_raw_handle(), &mut information)
    };
    if ok == 0
    {
        return None;
    }
    return Some(information.number_of_links as u64);
}

#[cfg(not(windows))]
pub(crate) fn link_count(_path: &Path) -> Option<u64>
{
    return None;
}
