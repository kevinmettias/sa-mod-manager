//! The folders of the user that Windows knows by an id, wherever they were moved to.

use std::path::PathBuf;

/// A folder of the user.
#[derive(Clone, Copy, Debug)]
pub(super) enum KnownFolder
{
    Documents,
    Downloads,
}

/// A GUID ends in eight bytes.
#[cfg(windows)]
const GUID_TAIL_BYTES: usize = 8;

/// Win32 KNOWNFOLDERID layout: field order and padding must match the ABI.
#[cfg(windows)]
// the layout mirrors the Win32 structure the shell call reads; field order and padding must match that ABI
#[repr(C)]
struct KnownFolderId
{
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; GUID_TAIL_BYTES],
}

#[cfg(windows)]
const FOLDERID_DOCUMENTS: KnownFolderId = KnownFolderId {
    data1: 0xFDD3_9AD0,
    data2: 0x238F,
    data3: 0x46AF,
    data4: [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7],
};

#[cfg(windows)]
const FOLDERID_DOWNLOADS: KnownFolderId = KnownFolderId {
    data1: 0x374D_E290,
    data2: 0x123F,
    data3: 0x4565,
    data4: [0x91, 0x64, 0x39, 0xC4, 0x92, 0x5E, 0x46, 0x7B],
};

/// Where Windows says that this folder of the user is.
#[cfg(windows)]
pub(super) fn known_folder(folder: KnownFolder) -> Option<PathBuf>
{
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;

    #[link(name = "shell32")]
    unsafe extern "system"
    {
        fn SHGetKnownFolderPath(
            folder: *const KnownFolderId,
            flags: u32,
            token: *mut c_void,
            path: *mut *mut u16,
        ) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system"
    {
        fn CoTaskMemFree(memory: *mut c_void);
    }

    let id = match folder
    {
        KnownFolder::Documents => &FOLDERID_DOCUMENTS,
        KnownFolder::Downloads => &FOLDERID_DOWNLOADS,
    };
    let mut raw: *mut u16 = std::ptr::null_mut();
    // SAFETY: the folder id is a valid KNOWNFOLDERID, a null token names the current user, and `raw` is a live out pointer the call fills with a CoTaskMem string.
    let result = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut raw) };
    let path = if result == 0 && !raw.is_null()
    {
        // SAFETY: on success `raw` points at a NUL-terminated UTF-16 string the call allocated; it is read up to its terminator before being freed below, through the same valid pointer.
        let units = unsafe {
            let length = (0..).take_while(|&index| *raw.add(index) != 0).count();
            std::slice::from_raw_parts(raw, length)
        };
        Some(PathBuf::from(std::ffi::OsString::from_wide(units)))
    }
    else
    {
        None
    };
    // SAFETY: the string is freed exactly once with CoTaskMemFree, as SHGetKnownFolderPath requires whether it succeeded or not; a null pointer is accepted.
    unsafe
    {
        CoTaskMemFree(raw.cast());
    }
    return path.filter(|path| !path.as_os_str().is_empty());
}

#[cfg(not(windows))]
pub(super) fn known_folder(_folder: KnownFolder) -> Option<PathBuf>
{
    return None;
}
