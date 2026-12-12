use crate::prelude::*;

/// A retention window is expressed in days.
const SECONDS_PER_DAY: u64 = 24 * 60 * 60;
use std::time::{Duration, SystemTime};

/// Default number of recent transaction journals (and their backups) to keep.
pub(crate) const DEFAULT_GC_KEEP: usize = 20;
/// How long trashed state is kept before it is permanently deleted.
pub(crate) const DEFAULT_TRASH_RETENTION_DAYS: u64 = 7;
/// Transient staging/orphan folders younger than this are left alone, so an
/// in-progress import or analysis is never pulled out from under itself.
const MIN_TRANSIENT_AGE: Duration = Duration::from_secs(24 * 60 * 60);
/// Content-addressed backup-store entries are only a dedupe source; backups hold
/// their own hardlinks, so old store entries are safe to remove.
const BACKUP_STORE_RETENTION_DAYS: u64 = 90;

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

/// Compute what `gc` would remove, keeping the newest `keep` transactions.
#[cfg(test)]
pub(crate) fn collect_gc(game_root: &Path, keep: usize) -> Result<GcReport, AppError>
{
    let options = GcOptions {
        keep,
        ..Default::default()
    };
    return collect_gc_with(game_root, &options);
}

pub(crate) fn collect_gc_with(game_root: &Path, options: &GcOptions) -> Result<GcReport, AppError>
{
    let state = state_directory(game_root);
    let mut report = GcReport::default();
    let mut protected = protected_txids(&state)?;
    protected.extend(runs_still_applied(game_root));
    let permanent = permanent_installs_still_applied(game_root, &state);
    protected.extend(permanent);
    // Transaction ids name files, which the game's file system compares
    // without case; the deploy history also folds them.
    let protected: BTreeSet<String> = protected
        .into_iter()
        .map(|txid| txid.to_ascii_lowercase())
        .collect();
    let age_cutoff = options
        .max_age_days
        .map(|days| unix_now().saturating_sub(days * SECONDS_PER_DAY));

    // Journals: keep the newest `keep` unprotected transactions unless they are
    // older than the age cap.
    let journals = journals_by_age(&state)?;
    let mut ranked = 0usize;
    let mut removed_txids: BTreeSet<String> = BTreeSet::new();
    for (path, txid, modified_unix) in journals
    {
        if protected.contains(&txid.to_ascii_lowercase())
        {
            continue;
        }
        let too_old = age_cutoff
            .map(|cutoff| modified_unix < cutoff)
            .unwrap_or(false);
        if ranked >= options.keep || too_old
        {
            report.freed_bytes += path_size(&path);
            report.journals.push(path);
            removed_txids.insert(txid);
        }
        else
        {
            ranked += 1;
        }
    }

    // Backups: those belonging to a removed journal, orphans, and (for the size
    // cap) the oldest remaining backups until the total fits.
    let backups_root = state.join("backups");
    let all_journal_txids: BTreeSet<String> = journals_by_age(&state)?
        .into_iter()
        .map(|(_, txid, _)| txid)
        .collect();
    let mut backup_entries: Vec<(PathBuf, u64, u64)> = Vec::new(); // path, bytes, mtime
    if let Ok(entries) = fs::read_dir(&backups_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if !path.is_dir()
            {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            // A run or install awaiting recovery needs its originals; its
            // journal is protected above, and so are its backups, from the
            // age and size caps alike.
            if protected.contains(&name.to_ascii_lowercase())
            {
                continue;
            }
            let mtime = modified_unix(&path);
            let bytes = backup_storage_share(&path);
            let orphan = !all_journal_txids.contains(&name);
            let too_old = age_cutoff.map(|cutoff| mtime < cutoff).unwrap_or(false);
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if removed_txids.contains(&name) || orphan || too_old
            {
                report.freed_bytes += bytes;
                report.backups.push(path);
            }
            else
            {
                backup_entries.push((path, bytes, mtime));
            }
        }
    }
    if let Some(cap) = options.max_bytes
    {
        let mut remaining: u64 = backup_entries.iter().map(|(_, bytes, _)| *bytes).sum();
        backup_entries.sort_by_key(|(_, _, mtime)| *mtime);
        for (path, bytes, _) in backup_entries
        {
            if remaining <= cap
            {
                break;
            }
            remaining = remaining.saturating_sub(bytes);
            report.freed_bytes += bytes;
            report.backups.push(path);
        }
    }

    // Staging and orphan import folders: only older than the transient window.
    let staging_age = age_cutoff
        .map(|cutoff| Duration::from_secs(unix_now().saturating_sub(cutoff)))
        .map(|age| age.max(MIN_TRANSIENT_AGE))
        .unwrap_or(MIN_TRANSIENT_AGE);
    let staging_root = state.join("staging");
    if let Ok(entries) = fs::read_dir(&staging_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if path.is_dir() && is_older_than(&path, staging_age)
            {
                report.freed_bytes += path_size(&path);
                report.staging.push(path);
            }
        }
    }
    // Scratch a command keeps under tmp/ only while it works (an unpacked
    // package under analysis, deep inspection, a VFS launch's staging) stays
    // there when its process is killed.
    let scratch_root = state.join("tmp");
    collect_stale_scratch(&scratch_root, staging_age, &mut report);
    // Atomic writes leave a sibling `.<name>.staging-<pid>-<n>` file when the
    // process dies between create and rename. After the transient window they
    // are debris, wherever they sit under the manager state.
    // Trash is already collected (re-trashing its debris would keep it
    // forever), and staging/ and tmp/ entries are taken whole above.
    let not_debris = [super::trash::trash_root(game_root), staging_root.clone(), scratch_root];
    collect_stale_staging_files(&state, &not_debris, staging_age, &mut report);
    collect_orphan_sources(&state.join("library"), staging_age, &mut report);

    // Local-package manifests are only meaningful while their mod config exists
    // (adopted mods). A stale manifest with no config is an orphan.
    let local_root = state.join("local-packages");
    if let Ok(entries) = fs::read_dir(&local_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if !path.is_dir() || !is_older_than(&path, staging_age)
            {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !state.join("mods").join(&name).join("mod.json").is_file()
            {
                report.freed_bytes += path_size(&path);
                report.local_packages.push(path);
            }
        }
    }

    // Old content-addressed store entries: safe to drop because each backup has
    // its own hardlink to the data.
    let store_root = state.join("backup-store");
    let store_age = Duration::from_secs(
        options
            .max_age_days
            .unwrap_or(BACKUP_STORE_RETENTION_DAYS)
            .max(1)
            * SECONDS_PER_DAY,
    );
    if let Ok(entries) = fs::read_dir(&store_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if path.is_file() && is_older_than(&path, store_age)
            {
                report.freed_bytes += path_size(&path);
                report.backup_store.push(path);
            }
        }
    }

    // Trash older than the retention window is permanently removed.
    let trash_cutoff = unix_now().saturating_sub(options.trash_retention_days * SECONDS_PER_DAY);
    if let Ok(batches) = super::trash::list_trash(game_root)
    {
        for batch in batches
        {
            if batch.created_unix <= trash_cutoff
            {
                report.expired_trash_bytes += batch.bytes;
            }
        }
    }
    return Ok(report);
}

fn protected_txids(state: &Path) -> Result<BTreeSet<String>, AppError>
{
    let mut protected = BTreeSet::new();
    let pending_root = state.join("pending-runs");
    if let Ok(entries) = fs::read_dir(&pending_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if let Some(stem) = path.file_stem().and_then(OsStr::to_str)
            {
                protected.insert(stem.to_string());
            }
            if let Ok(text) = fs::read_to_string(&path)
            {
                protect_journal_entries(&text, &mut protected);
            }
        }
    }
    if let Ok(text) = fs::read_to_string(state.join("install.lock"))
    {
        for line in text.lines()
        {
            if let Some(value) = line.strip_prefix("txid=")
            {
                protected.insert(unescape_value(value));
            }
        }
    }
    return Ok(protected);
}

/// Permanent installs still in the game folder. `install --permanent` leaves
/// its files in place, and its journal and backups are how `rollback` takes
/// them back out, so they are kept until the deploy history records that
/// rollback (as it does for runs). The header says what a journal records,
/// since a package can be named like a run: an install's names its
/// `package_id` and has no `mode`.
pub(crate) fn permanent_installs_still_applied(game_root: &Path, state: &Path) -> BTreeSet<String>
{
    let rolled_back: BTreeSet<String> = crate::planning::read_deploy_history(game_root)
        .into_iter()
        .filter(|event| event.kind == "rolled-back")
        .map(|event| {
            let name = event.journal.rsplit('/').next().unwrap_or(&event.journal);
            return name.strip_suffix(".journal").unwrap_or(name).to_string();
        })
        .collect();
    let Ok(entries) = fs::read_dir(state.join("journals")) else {
        return BTreeSet::new();
    };
    let mut applied = BTreeSet::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(txid) = name.strip_suffix(".journal") else {
            continue;
        };
        if rolled_back.contains(&txid.to_ascii_lowercase()) || !has_permanent_install_record(&entry.path())
        {
            continue;
        }
        applied.insert(txid.to_string());
    }
    return applied;
}

/// Whether a journal's header is a permanent install's. Only the header is
/// read: an install journal holds a line per copied file.
fn has_permanent_install_record(journal: &Path) -> bool
{
    use std::io::BufRead;
    /// The header lines a journal writes before its first record.
    const HEADER_LINES: usize = 16;
    let Ok(file) = fs::File::open(journal) else {
        return false;
    };
    let mut package = false;
    for line in std::io::BufReader::new(file)
        .lines()
        .take(HEADER_LINES)
        .map_while(Result::ok)
    {
        if line.starts_with("mode=")
        {
            return false;
        }
        package |= line.starts_with("package_id=");
    }
    return package;
}
