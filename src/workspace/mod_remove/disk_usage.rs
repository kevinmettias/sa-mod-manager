//! The bytes a mod's folders take, reported by the removal plan.

use super::{Path, collect_files_recursive, fs};

pub(super) fn directory_size(path: &Path) -> u64
{
    return collect_files_recursive(path)
        .map(|files| {
            files
                .iter()
                .filter_map(|file| fs::metadata(file).ok())
                .map(|metadata| metadata.len())
                .sum()
        })
        .unwrap_or(0);
}
