//! Moves all but the newest update plans, batches and snapshots to the trash.

use super::{Path, DryRun, AppError, plans_root, batches_root, snapshots_root, fs, PathBuf};

/// One record directory to prune and the running totals it updates.
pub(super) struct RecordPrune<'a>
{
    pub(super) directory: &'a Path,
    pub(super) kind: &'a str,
    pub(super) keep: usize,
    pub(super) dry_run: bool,
    pub(super) removed: &'a mut usize,
    pub(super) bytes: &'a mut u64,
}

/// Keep the newest `keep` update plans and batches; older files go to trash.
pub(crate) fn prune_records(
    game_root: &Path,
    keep: usize,
    dry_run: DryRun,
) -> Result<(usize, usize, u64), AppError>
{
    let dry_run = dry_run.is_check();
    let mut plans = 0usize;
    let mut batches = 0usize;
    let mut bytes = 0u64;
    prune_record_dir(
        game_root,
        RecordPrune {
            directory: &plans_root(game_root),
            kind: "update-plan",
            keep,
            dry_run,
            removed: &mut plans,
            bytes: &mut bytes,
        },
    )?;
    prune_record_dir(
        game_root,
        RecordPrune {
            directory: &batches_root(game_root),
            kind: "update-batch",
            keep,
            dry_run,
            removed: &mut batches,
            bytes: &mut bytes,
        },
    )?;
    // Snapshots are keyed by batch id; retain the same number of them. Their
    // count is not reported separately, but their bytes are.
    let mut snapshots = 0usize;
    prune_record_dir(
        game_root,
        RecordPrune {
            directory: &snapshots_root(game_root),
            kind: "update-snapshot",
            keep,
            dry_run,
            removed: &mut snapshots,
            bytes: &mut bytes,
        },
    )?;
    return Ok((plans, batches, bytes));
}

pub(super) fn prune_record_dir(
    game_root: &Path,
    prune: RecordPrune<'_>,
) -> Result<(), AppError>
{
    let RecordPrune {
        directory,
        kind,
        keep,
        dry_run,
        removed,
        bytes,
    } = prune;
    let Ok(entries) = fs::read_dir(directory) else {
        return Ok(());
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    let remove_count = files.len().saturating_sub(keep);
    if remove_count == 0
    {
        return Ok(());
    }
    // Order by modification time, then by file name so equal timestamps keep a
    // deterministic retention order.
    files.sort_by_key(|path| {
        (
            fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .ok(),
            path.file_name().map(|name| name.to_os_string()),
        )
    });
    for path in files.into_iter().take(remove_count)
    {
        *bytes = bytes.saturating_add(fs::metadata(&path).map_or(0, |metadata| metadata.len()));
        if !dry_run
        {
            super::super::trash::move_paths_to_trash(game_root, kind, &[path])?;
        }
        *removed = removed.saturating_add(1);
    }
    return Ok(());
}
