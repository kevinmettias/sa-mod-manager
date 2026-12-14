//! Copying a source into its staging file, synchronized, with permissions carried as `fs::copy` would.

use std::fs;
use std::io;
use std::path::Path;

pub(super) fn copy_and_sync(source: &Path, staging: &Path) -> io::Result<()>
{
    let mut input = fs::File::open(source).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("open copy source {}: {err}", source.display()),
        )
    })?;
    let mut output = fs::File::create(staging).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("create staging copy {}: {err}", staging.display()),
        )
    })?;
    io::copy(&mut input, &mut output).map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("copy {} to {}: {err}", source.display(), staging.display()),
        )
    })?;
    output.sync_all()?;
    carry_permissions(source, staging)?;
    return Ok(());
}

/// Unix mode bits (an executable script, a private 0600 file) are carried as
/// `fs::copy` would carry them.
#[cfg(not(windows))]
fn carry_permissions(source: &Path, staging: &Path) -> io::Result<()>
{
    if let Ok(metadata) = fs::metadata(source)
    {
        return fs::set_permissions(staging, metadata.permissions());
    }
    return Ok(());
}

/// On Windows the only permission `std` exposes is the read-only attribute,
/// and it is deliberately not carried. `MoveFileEx` and `DeleteFile` refuse a
/// read-only target, so a copy that inherited the attribute from an archive or
/// a copied folder could never again be replaced (a redeploy, the restore of
/// an original) or removed (an undo) by the manager that wrote it. A copy is
/// the caller's file; a read-only file the user marked stays a refusal, because
/// the replace onto it still fails.
#[cfg(windows)]
fn carry_permissions(_source: &Path, _staging: &Path) -> io::Result<()>
{
    return Ok(());
}
