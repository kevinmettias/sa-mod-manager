//! Modification times: journals ranked newest first, unix mtimes and the transient-age test.

use std::time::{Duration, SystemTime};
use super::{Path, PathBuf, AppError, fs};

pub(super) fn journals_by_age(state: &Path) -> Result<Vec<(PathBuf, String, u64)>, AppError>
{
    let journals_root = state.join("journals");
    let mut journals: Vec<(SystemTime, PathBuf, String)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&journals_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if !path.is_file()
            {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(txid) = name.strip_suffix(".journal") else {
                continue;
            };
            let modified = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            journals.push((modified, path, txid.to_string()));
        }
    }
    // Equal filesystem timestamps are possible on coarse-resolution or fast
    // filesystems; the transaction id is the deterministic tie-break.
    journals.sort_by_key(|(modified, _, txid)| {
        (std::cmp::Reverse(*modified), std::cmp::Reverse(txid.clone()))
    });
    return Ok(journals
        .into_iter()
        .map(|(modified, path, txid)| (path, txid, to_unix(modified)))
        .collect());
}

pub(super) fn to_unix(time: SystemTime) -> u64
{
    return time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

pub(super) fn modified_unix(path: &Path) -> u64
{
    return fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .map(to_unix)
        .unwrap_or(0);
}

pub(super) fn is_older_than(path: &Path, age: Duration) -> bool
{
    let Ok(modified) = fs::metadata(path).and_then(|metadata| metadata.modified()) else {
        return false;
    };
    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return false;
    };
    return elapsed >= age;
}
