//! NTFS block cloning of a base file, and the probe for whether the volume supports it.

use super::{Path, fs};

pub(super) const FSCTL_DUPLICATE_EXTENTS_TO_FILE: u32 = 0x0009_8344;

/// Clone a file with an NTFS block clone (FSCTL_DUPLICATE_EXTENTS_TO_FILE):
/// the destination gets its own extents, so later writes are independent, while
/// the data blocks are shared until modified. Best-effort: false means the
/// caller copies instead.
#[cfg(windows)]
pub(super) fn is_cloneable_file_block(source: &Path, destination: &Path) -> bool
{
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    // the layout mirrors the Win32 structure the system call reads, so field order and padding must match that ABI
    #[repr(C)]
    struct DuplicateExtentsData
    {
        file_handle: *mut c_void,
        source_offset: i64,
        target_offset: i64,
        byte_count: i64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system"
    {
        fn DeviceIoControl(
            device: *mut c_void,
            control: u32,
            input: *mut c_void,
            input_bytes: u32,
            output: *mut c_void,
            output_bytes: u32,
            returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
    }

    // CTL_CODE(FILE_DEVICE_FILE_SYSTEM, 209, METHOD_BUFFERED, FILE_WRITE_DATA)
    let Ok(source_file) = fs::File::open(source) else {
        return false;
    };
    let Ok(destination_file) = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
    else {
        return false;
    };
    let Ok(bytes) = source_file.metadata().map(|metadata| metadata.len()) else {
        let _ = fs::remove_file(destination);
        return false;
    };
    if bytes == 0
    {
        return source_file.metadata().is_ok();
    }
    if destination_file.set_len(bytes).is_err()
    {
        let _ = fs::remove_file(destination);
        return false;
    }
    // SAFETY: both raw handles belong to open files owned by locals; `data` is an initialised DuplicateExtentsData whose pointer and size match; a null output buffer with zero size is allowed, and `returned` is a live u32.
    let ok = unsafe {
        let mut data = DuplicateExtentsData {
            file_handle: source_file.as_raw_handle(),
            source_offset: 0,
            target_offset: 0,
            byte_count: bytes as i64,
        };
        let mut returned = 0u32;
        DeviceIoControl(
            destination_file.as_raw_handle(),
            FSCTL_DUPLICATE_EXTENTS_TO_FILE,
            &mut data as *mut DuplicateExtentsData as *mut c_void,
            std::mem::size_of::<DuplicateExtentsData>() as u32,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    drop(destination_file);
    if ok == 0
    {
        let _ = fs::remove_file(destination);
        return false;
    }
    return true;
}

#[cfg(not(windows))]
pub(super) fn is_cloneable_file_block(_source: &Path, _destination: &Path) -> bool
{
    return false;
}

/// Payload used to probe whether the volume supports a block clone.
pub(super) const CLONE_PROBE_BYTES: usize = 64 * 1024;

/// Whether this volume supports a block clone, probed with two small files in
/// the build destination. False means large assets will be copied, so the
/// disk-space preflight must reserve their full size.
pub(super) fn is_clone_supported(directory: &Path) -> bool
{
    let source = directory.join(".clone-probe-source");
    let destination = directory.join(".clone-probe-destination");
    let payload = vec![0u8; CLONE_PROBE_BYTES];
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if fs::write(&source, &payload).is_err() || fs::write(&destination, &payload).is_err()
    {
        let _ = fs::remove_file(&source);
        let _ = fs::remove_file(&destination);
        return false;
    }
    let supported = is_cloneable_file_block(&source, &destination);
    let _ = fs::remove_file(&source);
    let _ = fs::remove_file(&destination);
    return supported;
}
