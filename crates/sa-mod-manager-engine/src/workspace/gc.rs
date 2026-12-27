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
pub use self::pruning::{run_gc, run_gc_with};

/// Default number of recent transaction journals (and their backups) to keep.
pub const DEFAULT_GC_KEEP: usize = 20;
/// How long trashed state is kept before it is permanently deleted.
pub(crate) const DEFAULT_TRASH_RETENTION_DAYS: u64 = 7;

#[derive(Clone, Debug)]
pub struct GcOptions
{
    pub keep: usize,
    pub max_bytes: Option<u64>,
    pub max_age_days: Option<u64>,
    pub trash_retention_days: u64,
    /// Move pruned state to trash (recoverable) instead of deleting it.
    pub trash: bool,
    pub dry_run: bool,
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
pub struct GcReport
{
    pub journals: Vec<PathBuf>,
    pub backups: Vec<PathBuf>,
    pub staging: Vec<PathBuf>,
    pub orphan_sources: Vec<PathBuf>,
    pub local_packages: Vec<PathBuf>,
    pub backup_store: Vec<PathBuf>,
    pub freed_bytes: u64,
    pub trash_batches: Vec<PathBuf>,
    pub expired_trash_bytes: u64,
}

impl GcReport
{
    pub fn is_empty(&self) -> bool
    {
        return self.journals.is_empty()
            && self.backups.is_empty()
            && self.staging.is_empty()
            && self.orphan_sources.is_empty()
            && self.local_packages.is_empty()
            && self.backup_store.is_empty()
            && self.expired_trash_bytes == 0;
    }

    pub fn summary(&self) -> String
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
