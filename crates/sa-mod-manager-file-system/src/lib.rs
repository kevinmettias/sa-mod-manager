//! Atomic file-system primitives extracted for reuse by XVPE.
#![doc = include_str!("../docs/api/lib.md")]


// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

mod write;
pub mod sandbox_fs;

pub use write::{
    copy_file_atomic, remove_file_retrying, replace_with_staged, write_bytes_atomic,
    write_text_atomic,
};

/// A Windows drive-qualified path begins with `X:`; MAX_PATH bounds the rest.
const DRIVE_PREFIX_CHARS: usize = 2;
const MIN_DRIVE_PATH_CHARS: usize = 3;
#[cfg(test)]
const MAX_PATH_CHARS: usize = 260;
#[cfg(test)]
const MAX_DIRECTORY_NAME_CHARS: usize = 245;
/// Win32 errors that mean a file is temporarily unusable.
const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_SHARING_VIOLATION: i32 = 32;

/// Windows file APIs stop at `MAX_PATH` unless the path carries the
/// extended-length prefix. Game environments nest mod payloads several
/// directories deep, so an ordinary 250-character destination plus the
/// staging suffix fails even though the file name itself is legal. Prefixing
/// absolute paths here keeps every atomic write inside the same namespace.
#[cfg(windows)]
fn extended_path(path: &Path) -> PathBuf
{
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    // Verbatim paths bypass Win32 separator normalization, so a path that
    // arrived with forward slashes must be normalized before prefixing.
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .map(|unit| if unit == b'/' as u16 { b'\\' as u16 } else { unit })
        .collect();
    if wide.starts_with(&[b'\\' as u16, b'\\' as u16, b'?' as u16, b'\\' as u16])
    {
        return PathBuf::from(OsString::from_wide(&wide));
    }
    if wide.starts_with(&[b'\\' as u16, b'\\' as u16])
    {
        let mut name = OsString::from("\\\\?\\UNC\\");
        name.push(OsString::from_wide(
            wide.get(DRIVE_PREFIX_CHARS..).unwrap_or_default(),
        ));
        return PathBuf::from(name);
    }
    let absolute_drive = wide.len() >= MIN_DRIVE_PATH_CHARS
        && wide.get(1) == Some(&(b':' as u16))
        && matches!(
            wide.get(DRIVE_PREFIX_CHARS),
            Some(&unit) if unit == b'\\' as u16 || unit == b'/' as u16
        );
    if absolute_drive
    {
        let mut name = OsString::from("\\\\?\\");
        name.push(OsString::from_wide(&wide));
        return PathBuf::from(name);
    }
    return path.to_path_buf();
}

#[cfg(not(windows))]
fn extended_path(path: &Path) -> PathBuf
{
    return path.to_path_buf();
}


/// Clear the read-only attribute of an existing file so it can be replaced or
/// Clear the read-only attribute so the manager can replace or remove a file.
#[cfg(windows)]
#[doc = include_str!("../docs/api/clear_read_only_cfg2.md")]
pub fn clear_read_only(path: &Path) -> io::Result<()>
{
    let path = extended_path(path);
    let Ok(metadata) = fs::symlink_metadata(&path) else {
        return Ok(());
    };
    let mut permissions = metadata.permissions();
    if !metadata.is_file() || !permissions.readonly()
    {
        return Ok(());
    }
    // On Windows this clears only the read-only attribute.
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    return fs::set_permissions(&path, permissions);
}

/// Mark an existing file read-only again.
#[doc = include_str!("../docs/api/mark_read_only.md")]
pub fn mark_read_only(path: &Path) -> io::Result<()>
{
    let path = extended_path(path);
    let metadata = fs::metadata(&path)?;
    let mut permissions = metadata.permissions();
    if permissions.readonly()
    {
        return Ok(());
    }
    permissions.set_readonly(true);
    return fs::set_permissions(&path, permissions);
}

/// Elsewhere a rename replaces, and an unlink removes, a read-only file as it
/// is: nothing to clear.
#[cfg(not(windows))]
#[doc = include_str!("../docs/api/clear_read_only_cfg1.md")]
pub fn clear_read_only(_path: &Path) -> io::Result<()>
{
    return Ok(());
}
