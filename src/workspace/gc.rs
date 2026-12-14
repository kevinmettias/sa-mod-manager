use crate::prelude::*;

mod candidates;
mod protected_transactions;
mod modification_age;
mod transient_debris;
mod disk_usage;
mod pruning;

#[cfg(test)]
pub(crate) use self::candidates::collect_gc;
pub(crate) use self::candidates::collect_gc_with;
use self::protected_transactions::protected_txids;
pub(crate) use self::protected_transactions::{applied_runs, permanent_installs_still_applied, runs_still_applied};
use self::modification_age::{is_older_than, journals_by_age, modified_unix};
use self::transient_debris::{collect_orphan_sources, collect_stale_scratch, collect_stale_staging_files};
use self::disk_usage::{backup_storage_share, path_size};
pub(crate) use self::pruning::{run_gc, run_gc_with};

/// Default number of recent transaction journals (and their backups) to keep.
pub(crate) const DEFAULT_GC_KEEP: usize = 20;
/// How long trashed state is kept before it is permanently deleted.
pub(crate) const DEFAULT_TRASH_RETENTION_DAYS: u64 = 7;

#[derive(Clone, Debug)]
pub(crate) struct GcOptions
{
    pub(crate) keep: usize,
    pub(crate) max_bytes: Option<u64>,
    pub(crate) max_age_days: Option<u64>,
    pub(crate) trash_retention_days: u64,
    /// Move pruned state to trash (recoverable) instead of deleting it.
    pub(crate) trash: bool,
    pub(crate) dry_run: bool,
}

impl Default for GcOptions
{
    fn default() -> Self
    {
        return Self {
            keep: DEFAULT_GC_KEEP,
            max_bytes: None,
            max_age_days: None,
            trash_retention_days: DEFAULT_TRASH_RETENTION_DAYS,
            trash: true,
            dry_run: false,
        };
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct GcReport
{
    pub(crate) journals: Vec<PathBuf>,
    pub(crate) backups: Vec<PathBuf>,
    pub(crate) staging: Vec<PathBuf>,
    pub(crate) orphan_sources: Vec<PathBuf>,
    pub(crate) local_packages: Vec<PathBuf>,
    pub(crate) backup_store: Vec<PathBuf>,
    pub(crate) freed_bytes: u64,
    pub(crate) trash_batches: Vec<PathBuf>,
    pub(crate) expired_trash_bytes: u64,
}

impl GcReport
{
    pub(crate) fn is_empty(&self) -> bool
    {
        return self.journals.is_empty()
            && self.backups.is_empty()
            && self.staging.is_empty()
            && self.orphan_sources.is_empty()
            && self.local_packages.is_empty()
            && self.backup_store.is_empty()
            && self.expired_trash_bytes == 0;
    }

    pub(crate) fn summary(&self) -> String
    {
        return format!(
            "{} journal(s), {} backup set(s), {} staging item(s), {} orphan source folder(s), {} local package(s), {} store entry(s); {} freed; {} expired trash",
            self.journals.len(),
            self.backups.len(),
            self.staging.len(),
            self.orphan_sources.len(),
            self.local_packages.len(),
            self.backup_store.len(),
            human_bytes(self.freed_bytes),
            human_bytes(self.expired_trash_bytes)
        );
    }
}

#[cfg(test)]
mod tests;
