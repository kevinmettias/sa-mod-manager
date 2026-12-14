//! Atomic write, copy and replace primitives.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use super::extended_path;

mod staging_path;
mod staged_copy;
mod durable_replace;

use self::staging_path::{parent_directory, staging_sibling};
use self::staged_copy::copy_and_sync;
use self::durable_replace::{
    REPLACE_ATTEMPTS, REPLACE_RETRY_DELAY, is_transient_rename, replace_file, replace_staging,
};

/// Write `text` to `path` atomically.
#[doc = include_str!("../docs/api/write_text_atomic.md")]
pub fn write_text_atomic(path: &Path, text: &str) -> io::Result<()>
{
    return write_bytes_atomic(path, text.as_bytes());
}

/// Byte-level form of [`write_text_atomic`] for content that is not UTF-8.
#[doc = include_str!("../docs/api/write_bytes_atomic.md")]
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> io::Result<()>
{
    let path = extended_path(path);
    let parent = parent_directory(&path);
    fs::create_dir_all(parent)?;
    let staging = staging_sibling(&path);
    let written = (|| -> io::Result<()> {
        let mut file = fs::File::create(&staging).map_err(|err| {
            io::Error::new(
                err.kind(),
                format!("create staging file {}: {err}", staging.display()),
            )
        })?;
        file.write_all(bytes)?;
        file.sync_all()?;
        return Ok(());
    })();
    if let Err(err) = written
    {
        // A failed write must not leave a sibling staging file behind; if that
        // cleanup fails too, the caller hears both failures.
        if let Err(cleanup) = fs::remove_file(&staging)
        {
            return Err(io::Error::new(
                err.kind(),
                format!(
                    "{err}; the staging file {} could not be removed: {cleanup}",
                    staging.display()
                ),
            ));
        }
        return Err(err);
    }
    return replace_staging(&staging, &path);
}

/// Copy `source` over `destination` through a sibling staging file, fsync, then
/// an atomic replace.
#[doc = include_str!("../docs/api/copy_file_atomic.md")]
pub fn copy_file_atomic(source: &Path, destination: &Path) -> io::Result<()>
{
    let source = extended_path(source);
    let destination = extended_path(destination);
    let parent = parent_directory(&destination);
    fs::create_dir_all(parent)?;
    let staging = staging_sibling(&destination);
    if let Err(err) = copy_and_sync(&source, &staging)
    {
        if let Err(cleanup) = fs::remove_file(&staging)
        {
            return Err(io::Error::new(
                err.kind(),
                format!(
                    "{err}; the staging copy {} could not be removed: {cleanup}",
                    staging.display()
                ),
            ));
        }
        return Err(err);
    }
    return replace_staging(&staging, &destination);
}

/// Move a caller's fully written, synchronized staging file over
/// `destination`, retrying the transient refusals a scanner or indexer holding
/// the destination produces.
#[doc = include_str!("../docs/api/replace_with_staged.md")]
pub fn replace_with_staged(staging: &Path, destination: &Path) -> io::Result<()>
{
    return replace_file(&extended_path(staging), &extended_path(destination));
}

/// Delete a file, retrying the transient refusals a scanner or indexer holding
/// it without delete sharing produces, as a replace does.
#[doc = include_str!("../docs/api/remove_file_retrying.md")]
pub fn remove_file_retrying(path: &Path) -> io::Result<()>
{
    let path = extended_path(path);
    let mut attempt: usize = 0;
    let outcome = loop
    {
        match fs::remove_file(&path)
        {
            Ok(()) => break Ok(()),
            Err(err)
                if attempt.saturating_add(1) < REPLACE_ATTEMPTS
                    && is_transient_rename(&err) =>
            {
                attempt = attempt.saturating_add(1);
                std::thread::sleep(REPLACE_RETRY_DELAY);
            }
            Err(err) => break Err(err),
        }
    };
    return outcome;
}

#[cfg(test)]
mod tests;
