//! Applying a gc report: expire old trash, then trash or delete every collected path.

use super::{Path, DryRun, GcReport, AppError, GcOptions, collect_gc_with, ErrorContext, fs};

/// Apply [`collect_gc`] with defaults.
pub(crate) fn run_gc(game_root: &Path, keep: usize, dry_run: DryRun) -> Result<GcReport, AppError>
{
    let dry_run = dry_run.is_check();
    let options = GcOptions {
        keep,
        dry_run,
        ..Default::default()
    };
    return run_gc_with(game_root, &options);
}

pub(crate) fn run_gc_with(game_root: &Path, options: &GcOptions) -> Result<GcReport, AppError>
{
    let mut report = collect_gc_with(game_root, options)?;
    if options.dry_run
    {
        return Ok(report);
    }
    // Expire old trash first so the disk is actually reclaimed.
    super::super::trash::prune_trash(game_root, options.trash_retention_days)?;
    if options.trash
    {
        for (kind, paths) in [
            ("journals", &report.journals),
            ("backups", &report.backups),
            ("staging", &report.staging),
            ("orphan-sources", &report.orphan_sources),
            ("local-packages", &report.local_packages),
            ("backup-store", &report.backup_store),
        ]
        {
            if let Some(batch) = super::super::trash::move_paths_to_trash(game_root, kind, paths)?
            {
                report.trash_batches.push(batch);
            }
        }
    }
    else
    {
        for path in report
            .journals
            .iter()
            .chain(report.backups.iter())
            .chain(report.staging.iter())
            .chain(report.orphan_sources.iter())
            .chain(report.local_packages.iter())
            .chain(report.backup_store.iter())
        {
            remove_path(path)?;
        }
    }
    return Ok(report);
}

pub(super) fn remove_path(path: &Path) -> Result<(), AppError>
{
    if path.is_dir()
    {
        return fs::remove_dir_all(path)
            .with_context(|| format!("remove {}", path.display()));
    }
    return fs::remove_file(path).with_context(|| format!("remove {}", path.display()));
}
