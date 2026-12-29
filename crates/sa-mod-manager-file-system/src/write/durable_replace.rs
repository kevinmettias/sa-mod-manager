//! The retrying, durable rename of a staging file over its destination, and the cleanup when it fails.

use std::fs;
use std::io;
use std::path::Path;
use crate::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION};

pub(super) fn replace_staging(staging: &Path, destination: &Path) -> io::Result<()>
{
    return match replace_file(staging, destination)
    {
        Ok(()) => Ok(()),
        Err(err) => Err(replace_failure(staging, destination, err)),
    };
}

/// The replace error, including a staging cleanup that also failed.
fn replace_failure(staging: &Path, destination: &Path, err: io::Error) -> io::Error
{
    let cleanup = fs::remove_file(staging);
    let mut message = format!(
        "replace {} with {}: {err}",
        destination.display(),
        staging.display()
    );
    if let Err(cleanup_err) = cleanup
    {
        message.push_str(&format!(
            "; the staging file {} could not be removed: {cleanup_err}",
            staging.display()
        ));
    }
    return io::Error::new(err.kind(), message);
}

/// How many times to retry a rename that a concurrent reader or scanner has
/// transiently refused, and how long to wait between attempts. Two seconds in all: on a
/// busy computer a scanner lets go of a file a good deal later than on an idle one.
pub(super) const REPLACE_ATTEMPTS: usize = 80;

pub(super) const REPLACE_RETRY_DELAY: std::time::Duration =
    std::time::Duration::from_millis(25);

/// Rename the synchronized staging file over the destination. Windows can
/// refuse a replace while another handle holds the target without delete
/// sharing (antivirus, indexer, a game reading a config); that refusal is
/// transient, so it is retried. On unix the destination and its directory are
/// synchronized after the rename so the rename itself is durable; on Windows
/// the write-through rename provides that flush.
pub(super) fn replace_file(staging: &Path, destination: &Path) -> io::Result<()>
{
    let mut attempt: usize = 0;
    loop
    {
        match rename_replace(staging, destination)
        {
            Ok(()) => break,
            Err(err)
                if attempt.saturating_add(1) < REPLACE_ATTEMPTS
                    && is_transient_rename(&err) =>
            {
                attempt = attempt.saturating_add(1);
                std::thread::sleep(REPLACE_RETRY_DELAY);
            }
            Err(err) => return Err(err),
        }
    }
    sync_replaced(destination)?;
    return Ok(());
}

const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;

const MOVEFILE_WRITE_THROUGH: u32 = 0x8;

#[cfg(windows)]
fn rename_replace(staging: &Path, destination: &Path) -> io::Result<()>
{
    use std::os::windows::ffi::OsStrExt;

    unsafe extern "system" {
        fn MoveFileExW(
            existing_file_name: *const u16,
            new_file_name: *const u16,
            flags: u32,
        ) -> i32;
    }
    let mut source: Vec<u16> = staging.as_os_str().encode_wide().collect();
    source.push(0);
    let mut target: Vec<u16> = destination.as_os_str().encode_wide().collect();
    target.push(0);
    // SAFETY: both pointers reference NUL-terminated wide strings that live for
    // the duration of the call; the flag is a documented MoveFileEx value.
    let ok = unsafe {
        MoveFileExW(
            source.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0
    {
        return Err(io::Error::last_os_error());
    }
    return Ok(());
}

#[cfg(not(windows))]
fn rename_replace(staging: &Path, destination: &Path) -> io::Result<()>
{
    return fs::rename(staging, destination);
}

#[cfg(windows)]
pub(super) fn is_transient_rename(error: &io::Error) -> bool
{
    // ERROR_ACCESS_DENIED and ERROR_SHARING_VIOLATION are the two refusals a
    // sharing handle produces; both can clear when the other handle closes.
    return matches!(error.raw_os_error(), Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION));
}

#[cfg(not(windows))]
pub(super) fn is_transient_rename(_error: &io::Error) -> bool
{
    return false;
}

#[cfg(windows)]
fn sync_replaced(_destination: &Path) -> io::Result<()>
{
    // The rename above uses MOVEFILE_WRITE_THROUGH, which flushes the renamed
    // file before returning. Re-opening it immediately can transiently fail
    // while a scanner holds the new name, and repeating the flush would add no
    // durability the write-through rename did not already provide.
    return Ok(());
}

#[cfg(unix)]
fn sync_replaced(destination: &Path) -> io::Result<()>
{
    let file = fs::File::open(destination)?;
    file.sync_all()?;
    if let Some(parent) = destination.parent()
    {
        let directory = fs::File::open(parent)?;
        directory.sync_all()?;
    }
    return Ok(());
}

#[cfg(not(any(windows, unix)))]
fn sync_replaced(_destination: &Path) -> io::Result<()>
{
    return Ok(());
}
