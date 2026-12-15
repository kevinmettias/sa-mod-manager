//! Bytes a path or a hardlinked backup set takes on disk.

use super::{Path, collect_files_recursive, fs};

/// The disk a backup set takes, counting each file's size shared out across
/// its hard links. Identical originals are hardlinked through the backup
/// store, so two runs' backups of one file take its size once: counting
/// every link at full size made the size cap remove backups to free space
/// they share with others and never free. The shares of all of a file's
/// links add up to its size, so the backups' total stays the real total.
pub(super) fn backup_storage_share(path: &Path) -> u64
{
    return collect_files_recursive(path)
        .map(|files| {
            files
                .iter()
                .filter_map(|file| {
                    let size = fs::metadata(file).ok()?.len();
                    let links = super::super::cow::link_count(file).unwrap_or(1).max(1);
                    return size.checked_div(links);
                })
                .sum()
        })
        .unwrap_or(0);
}

pub(super) fn path_size(path: &Path) -> u64
{
    return if path.is_file() {
        fs::metadata(path).map(|metadata| metadata.len()).unwrap_or(0)
    } else {
        collect_files_recursive(path)
            .map(|files| {
                files
                    .iter()
                    .filter_map(|file| fs::metadata(file).ok())
                    .map(|metadata| metadata.len())
                    .sum()
            })
            .unwrap_or(0)
    };
}
