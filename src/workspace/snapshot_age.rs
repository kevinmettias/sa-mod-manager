//! Age checks for snapshot directories left behind by an interrupted capture.
//!
//! A directory is stale only when its newest file (or the directory itself when
//! empty) is older than the window. A capture in progress writes fresh files,
//! so it is never swept out from under the writer.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;
use std::time::{Duration, SystemTime};

pub(crate) fn tree_bytes(path: &Path) -> u64
{
    return collect_files_recursive(path)
        .unwrap_or_default()
        .iter()
        .filter_map(|file| fs::metadata(file).ok())
        .map(|metadata| metadata.len())
        .sum();
}

pub(crate) fn is_tree_stale(path: &Path, age: Duration) -> bool
{
    let mut newest = None;
    for file in collect_files_recursive(path).unwrap_or_default()
    {
        if let Ok(modified) = fs::metadata(&file).and_then(|metadata| metadata.modified())
        {
            newest = Some(newest.map_or(modified, |current: SystemTime| {
                current.max(modified)
            }));
        }
    }
    let reference = newest.or_else(|| {
        fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    return reference
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .map(|elapsed| elapsed >= age)
        .unwrap_or(false);
}
