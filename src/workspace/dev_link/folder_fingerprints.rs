//! Per-file fingerprints and file totals of a working folder, and the drift between two fingerprint sets.

use crate::prelude::{BTreeMap, collect_files_recursive};
use serde::Serialize;
use std::fs;
use std::path::Path;

pub(super) fn folder_file_totals(path: &Path) -> FolderFileTotals
{
    if !path.is_dir()
    {
        return FolderFileTotals { files: 0, bytes: 0 };
    }
    let Ok(files) = collect_files_recursive(path) else {
        return FolderFileTotals { files: 0, bytes: 0 };
    };
    let mut count = 0usize;
    let mut bytes = 0u64;
    for file in files.iter().filter(|file| file.is_file())
    {
        count = count.saturating_add(1);
        let size = fs::metadata(file).map_or(0, |metadata| metadata.len());
        bytes = bytes.saturating_add(size);
    }
    return FolderFileTotals { files: count, bytes };
}

pub(super) fn fingerprint_drift(
    recorded: &BTreeMap<String, String>,
    current: &BTreeMap<String, String>,
) -> LocalPackageDrift
{
    let mut changed = Vec::new();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    for (path, fingerprint) in current
    {
        match recorded.get(path)
        {
            Some(previous) if previous == fingerprint =>
            {}
            Some(_) => changed.push(path.clone()),
            None => added.push(path.clone()),
        }
    }
    for path in recorded.keys()
    {
        if !current.contains_key(path)
        {
            removed.push(path.clone());
        }
    }
    return LocalPackageDrift {
        changed,
        added,
        removed,
    };
}

/// File names that changed, appeared or vanished since the link was recorded.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct LocalPackageDrift
{
    pub(crate) changed: Vec<String>,
    pub(crate) added: Vec<String>,
    pub(crate) removed: Vec<String>,
}

pub(super) struct FolderFileTotals
{
    pub(super) files: usize,
    pub(super) bytes: u64,
}

/// Cheap per-file fingerprint: size and modification time. A dev working folder
/// does not need content hashes for a change overview; the copy engine still
/// compares bytes when it deploys.
pub(super) fn folder_fingerprints(path: &Path) -> BTreeMap<String, String>
{
    let Ok(files) = collect_files_recursive(path) else
    {
        return BTreeMap::new();
    };
    let mut fingerprints = BTreeMap::new();
    for file in files.iter().filter(|file| file.is_file())
    {
        let Ok(relative) = file.strip_prefix(path) else
        {
            continue;
        };
        let name = relative.to_string_lossy().replace('\\', "/");
        let Ok(metadata) = fs::metadata(file) else
        {
            continue;
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        fingerprints.insert(name, format!("{}:{modified}", metadata.len()));
    }
    return fingerprints;
}
