//! Unique staging-file names beside a destination, and the directory they live in.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static STAGING_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(super) fn parent_directory(path: &Path) -> &Path
{
    return path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
}

pub(super) fn staging_sibling(path: &Path) -> PathBuf
{
    use std::ffi::OsStr;
    let name = path.file_name().and_then(OsStr::to_str).unwrap_or("state");
    // atomic-ordering: allow: the counter only makes the staging suffix unique; it publishes no payload
    let unique = STAGING_COUNTER.fetch_add(1, Ordering::Relaxed);
    return parent_directory(path).join(format!(".{name}.staging-{}-{unique}", std::process::id()));
}
