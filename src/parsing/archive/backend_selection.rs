//! Choosing the native zip reader or 7-Zip for a package.

use super::{Path, archive_password, OsStr, fs};

/// Whether reading an entry from this package is an in-process zip read
/// (cheap) rather than an external 7-Zip extraction (one process per entry).
pub(crate) fn is_package_reads_in_process(package: &Path) -> bool
{
    return archive_backend(package) == ArchiveBackend::NativeZip;
}

pub(super) fn archive_backend(package: &Path) -> ArchiveBackend
{
    return if is_native_zip_supported(package)
    {
        ArchiveBackend::NativeZip
    }
    else
    {
        ArchiveBackend::SevenZip
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ArchiveBackend
{
    NativeZip,
    SevenZip,
}

pub(super) fn is_native_zip_supported(package: &Path) -> bool
{
    // The native zip backend cannot decrypt. When a password is supplied, route
    // every zip through 7-Zip so encrypted entries can be read/extracted.
    if archive_password().is_some()
    {
        return false;
    }
    let is_zip = package_extension(package)
        .map(|ext| ext == "zip" || ext == "wrap")
        .unwrap_or(false);
    if !is_zip
    {
        return false;
    }
    // The native reader implements the common compression methods, not the
    // whole zip ecosystem (Deflate64, zstd, ...). When it refuses the archive
    // as unsupported, route every zip operation through 7-Zip so listing,
    // readme previews and extraction stay consistent.
    return !is_native_zip_rejecting(package);
}

pub(super) fn package_extension(package: &Path) -> Option<String>
{
    return package
        .extension()
        .and_then(OsStr::to_str)
        .map(|ext| ext.to_ascii_lowercase());
}

pub(super) const PROBE_ENTRY_LIMIT: usize = 32;

/// Whether the native zip reader refuses this archive as an unsupported zip
/// feature (as opposed to a missing file or a corrupt archive, which must keep
/// reporting their own error). The refusal surfaces when an entry reader is
/// created, so the probe builds readers for the first few entries; a zip using
/// an unusual compression method uses it for its compressed entries, which
/// appear in any real package long before this window ends.
pub(super) fn is_native_zip_rejecting(package: &Path) -> bool
{
    let Ok(file) = fs::File::open(package) else {
        return false;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return false;
    };
    let probe = archive.len().min(PROBE_ENTRY_LIMIT);
    for index in 0..probe
    {
        if matches!(
            archive.by_index(index),
            Err(zip::result::ZipError::UnsupportedArchive(_))
        )
        {
            return true;
        }
    }
    return false;
}
