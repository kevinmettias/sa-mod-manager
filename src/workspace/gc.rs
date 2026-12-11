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
    let protected = protected_txids(&state)?;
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
        if protected.contains(&txid)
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
            if protected.contains(&name)
            {
                continue;
            }
            let mtime = modified_unix(&path);
            let bytes = path_size(&path);
            let orphan = !all_journal_txids.contains(&name);
            let too_old = age_cutoff.map(|cutoff| mtime < cutoff).unwrap_or(false);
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
    // Atomic writes leave a sibling `.<name>.staging-<pid>-<n>` file when the
    // process dies between create and rename. After the transient window they
    // are debris, wherever they sit under the manager state.
    // Trash is already collected (re-trashing its debris would keep it
    // forever), and staging/ folders are taken whole above.
    let not_debris = [super::trash::trash_root(game_root), staging_root.clone()];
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
    super::trash::prune_trash(game_root, options.trash_retention_days)?;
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
            if let Some(batch) = super::trash::move_paths_to_trash(game_root, kind, paths)?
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

fn journals_by_age(state: &Path) -> Result<Vec<(PathBuf, String, u64)>, AppError>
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

fn modified_unix(path: &Path) -> u64
{
    return fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .map(to_unix)
        .unwrap_or(0);
}

fn to_unix(time: SystemTime) -> u64
{
    return time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

/// Transactions that must not be garbage-collected: an active ephemeral run
/// (`.pending-runs/*.pending`) or a permanent install lock.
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

/// Collect transient source-swap leftovers from each mod's library directory.
fn collect_orphan_sources(directory: &Path, staging_age: Duration, report: &mut GcReport)
{
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let mod_dir = entry.path();
        if !mod_dir.is_dir()
        {
            continue;
        }
        let Ok(inner) = fs::read_dir(&mod_dir) else {
            continue;
        };
        for candidate in inner.filter_map(|candidate| candidate.ok())
        {
            let path = candidate.path();
            let name = candidate.file_name().to_string_lossy().to_string();
            let transient = name.starts_with(".pending-source-")
                || name.starts_with(".replaced-source-");
            if transient && is_older_than(&path, staging_age)
            {
                report.freed_bytes += path_size(&path);
                report.orphan_sources.push(path);
            }
        }
    }
}

/// Find `*.staging-*` debris files under the manager state, outside the
/// `skip` folders. Directory entries are walked without following links, so a
/// junction cannot pull the sweep out of the state tree.
/// Record the revisions named by a journal file's `journal=` lines.
fn protect_journal_entries(text: &str, protected: &mut BTreeSet<String>)
{
    for line in text.lines()
    {
        let Some(value) = line.strip_prefix("journal=") else {
            continue;
        };
        let Some(stem) = Path::new(value).file_stem().and_then(OsStr::to_str) else {
            continue;
        };
        protected.insert(stem.to_string());
    }
}

fn collect_stale_staging_files(
    directory: &Path,
    skip: &[PathBuf],
    age: Duration,
    report: &mut GcReport,
)
{
    let Ok(entries) = fs::read_dir(directory)
    else
    {
        return;
    };
    for entry in entries.flatten()
    {
        let Ok(file_type) = entry.file_type()
        else
        {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir()
        {
            if !skip.contains(&path)
            {
                collect_stale_staging_files(&path, skip, age, report);
            }
            continue;
        }
        if !file_type.is_file()
        {
            continue;
        }
        if entry.file_name().to_string_lossy().contains(".staging-")
            && is_older_than(&path, age)
        {
            report.freed_bytes += path_size(&path);
            report.staging.push(path);
        }
    }
}

fn is_older_than(path: &Path, age: Duration) -> bool
{
    let Ok(modified) = fs::metadata(path).and_then(|metadata| metadata.modified()) else {
        return false;
    };
    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return false;
    };
    return elapsed >= age;
}

fn path_size(path: &Path) -> u64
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

fn remove_path(path: &Path) -> Result<(), AppError>
{
    if path.is_dir()
    {
        return fs::remove_dir_all(path)
            .with_context(|| format!("remove {}", path.display()));
    }
    return fs::remove_file(path).with_context(|| format!("remove {}", path.display()));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the GC report under judgment is what these name.
    const SAMPLE_OLD_AGE_DAYS: u64 = 30;
    const SAMPLE_MIDDLE_AGE_DAYS: u64 = 20;
    const SAMPLE_NEW_AGE_DAYS: u64 = 10;
    const SAMPLE_JOURNAL_KEEP: usize = 2;
    const SAMPLE_STAMP_AGE_SECS: u64 = 60;
    const SAMPLE_FILE_BYTES: usize = 64;
    const SAMPLE_KEEP: usize = 10;
    const SAMPLE_MAX_BYTES: u64 = 100;
    const SAMPLE_TWO_DAYS_SECS: u64 = 2 * SECONDS_PER_DAY;
    const WIN32_GENERIC_READ: u32 = 0x100;
    const WIN32_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const SAMPLE_KEEP_TWENTY: usize = 20;
    const SAMPLE_TRASH_RETENTION_DAYS: u64 = 7;

    #[test]
    fn keeps_newest_transactions_and_moves_older_to_trash()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let journals = state.join("journals");
        let backups = state.join("backups");
        fs::create_dir_all(&journals).expect("create fixture");
        fs::create_dir_all(&backups).expect("create fixture");
        for (age, txid) in [(SAMPLE_OLD_AGE_DAYS, "old"), (SAMPLE_MIDDLE_AGE_DAYS, "middle"), (SAMPLE_NEW_AGE_DAYS, "new")]
        {
            let journal = journals.join(format!("{txid}.journal"));
            fs::write(&journal, "version=1\n").expect("write fixture");
            fs::File::options()
                .write(true)
                .open(&journal)
                .expect("open fixture")
                .set_modified(
                    SystemTime::now() - Duration::from_secs(age),
                )
                .expect("set fixture mtime");
            fs::create_dir_all(backups.join(txid)).expect("create fixture");
            fs::write(backups.join(txid).join("file.bin"), b"data").expect("write fixture");
        }

        let report = collect_gc(&root, 1).expect("collect");
        assert_eq!(report.journals.len(), SAMPLE_JOURNAL_KEEP, "only the newest is kept");

        let applied = run_gc(&root, 1, DryRun::Apply).expect("run gc");
        assert!(journals.join("new.journal").exists());
        assert!(!journals.join("old.journal").exists());
        assert!(backups.join("new").exists());
        assert!(!backups.join("old").exists());
        assert!(!applied.trash_batches.is_empty());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn equal_timestamps_use_the_transaction_id_as_a_deterministic_tiebreak()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-ties-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let journals = state.join("journals");
        fs::create_dir_all(&journals).expect("create fixture");
        let stamp = SystemTime::now() - Duration::from_secs(SAMPLE_STAMP_AGE_SECS);
        for txid in ["a-old", "b-middle", "c-new"]
        {
            let path = journals.join(format!("{txid}.journal"));
            fs::write(&path, "version=1\n").expect("write fixture");
            fs::File::options()
                .write(true)
                .open(&path)
                .expect("open fixture")
                .set_modified(stamp)
                .expect("set fixture mtime");
        }
        let report = collect_gc(&root, 1).expect("collect");
        assert_eq!(report.journals.len(), SAMPLE_JOURNAL_KEEP);
        assert!(
            !report.journals.iter().any(|path| path.ends_with("c-new.journal")),
            "the lexicographically latest txid is kept: {:?}",
            report.journals
        );
        assert!(
            report.journals.iter().any(|path| path.ends_with("a-old.journal")),
            "{:?}",
            report.journals
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn size_cap_removes_oldest_remaining_backups()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-size-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("journals")).expect("create fixture");
        for txid in ["a", "b"]
        {
            fs::write(state.join("journals").join(format!("{txid}.journal")), "version=1\n")
                .expect("write fixture");
            let backup = state.join("backups").join(txid);
            fs::create_dir_all(&backup).expect("create fixture");
            fs::write(backup.join("file.bin"), vec![0u8; SAMPLE_FILE_BYTES]).expect("write fixture");
        }
        let options = GcOptions {
            keep: SAMPLE_KEEP,
            max_bytes: Some(SAMPLE_MAX_BYTES),
            ..Default::default()
        };
        let report = collect_gc_with(&root, &options).expect("collect");
        assert_eq!(report.backups.len(), 1);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn collects_only_old_atomic_staging_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-debris-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        let stale = profiles.join("p.json.staging-1-0");
        let fresh = profiles.join("q.json.staging-2-0");
        fs::write(&stale, b"partial").expect("write stale");
        fs::write(&fresh, b"live").expect("write fresh");
        fs::File::options()
            .write(true)
            .open(&stale)
            .expect("open stale")
            .set_modified(SystemTime::now() - Duration::from_secs(SAMPLE_TWO_DAYS_SECS))
            .expect("age stale");
        let report = collect_gc(&root, DEFAULT_GC_KEEP).expect("collect");
        assert!(
            report.staging.iter().any(|path| path == &stale),
            "old debris is collected"
        );
        assert!(
            !report.staging.iter().any(|path| path == &fresh),
            "a fresh staging file may belong to a live writer"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    /// Make a file or folder look two days old.
    fn backdate(path: &Path)
    {
        let mut options = fs::File::options();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_WRITE_ATTRIBUTES, with backup semantics so a folder opens.
            options
                .access_mode(WIN32_GENERIC_READ)
                .custom_flags(WIN32_FLAG_BACKUP_SEMANTICS);
        }
        #[cfg(not(windows))]
        {
            options.read(true);
        }
        options
            .open(path)
            .expect("open for backdating")
            .set_modified(SystemTime::now() - Duration::from_secs(SAMPLE_TWO_DAYS_SECS))
            .expect("backdate");
    }

    #[test]
    fn debris_inside_a_stale_staging_folder_is_collected_with_the_folder()
    {
        // The debris walk also descended into staging/, so a stale folder and
        // a stale `*.staging-*` file inside it were both listed. Trashing the
        // folder moved the file with it, the file's own move then failed, and
        // gc stopped half-way with a batch recording a file it never moved.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-staging-nested-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let folder = state_directory(&root).join("staging").join("old-import");
        fs::create_dir_all(&folder).expect("create fixture");
        let debris = folder.join("x.json.staging-1-0");
        fs::write(&debris, b"partial").expect("write fixture");
        backdate(&debris);
        backdate(&folder);

        let report = run_gc_with(&root, &GcOptions::default()).expect("gc completes");

        assert_eq!(report.staging, vec![folder.clone()]);
        assert!(!folder.exists());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn trashed_debris_is_not_collected_again()
    {
        // Debris already in trash/ still matched `*.staging-*` and was old, so
        // every gc moved it into a fresh batch: it never expired, and the
        // batch it left could no longer restore it.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-staging-trash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        let debris = profiles.join("p.json.staging-1-0");
        fs::write(&debris, b"partial").expect("write fixture");
        backdate(&debris);
        let first = run_gc_with(&root, &GcOptions::default()).expect("first gc");
        assert_eq!(first.staging, vec![debris]);

        let second = run_gc_with(&root, &GcOptions::default()).expect("second gc");

        assert!(second.staging.is_empty(), "{:?}", second.staging);
        assert!(second.trash_batches.is_empty(), "{:?}", second.trash_batches);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn pending_runs_are_protected()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-protect-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("journals")).expect("create fixture");
        fs::create_dir_all(state.join("pending-runs")).expect("create fixture");
        fs::write(state.join("journals").join("active.journal"), "version=1\n")
            .expect("write fixture");
        fs::write(
            state.join("pending-runs").join("active.pending"),
            "journal=/game/.sa-mod-manager/journals/active.journal\n",
        )
        .expect("write fixture");
        let report = collect_gc(&root, 0).expect("collect");
        assert!(!report.journals.iter().any(|path| path.ends_with("active.journal")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn the_backups_of_a_transaction_awaiting_recovery_are_kept()
    {
        // A pending run or an interrupted install keeps its journal, but the
        // size and age caps chose backups without checking protection: the
        // originals were trashed (or deleted with --permanent) and recovery
        // then failed with "missing backup", leaving the folder modded.
        for (marker, contents) in [
            ("pending-runs/active.pending", "journal=/g/.sa-mod-manager/journals/active.journal\n"),
            ("install.lock", "version=1\ntxid=active\n"),
        ]
        {
            let root = env::temp_dir().join(format!(
                "sa-mod-manager-gc-protect-backups-{}-{}-{}",
                std::process::id(),
                unix_now(),
                marker.len()
            ));
            let state = state_directory(&root);
            fs::create_dir_all(state.join("journals")).expect("create fixture");
            fs::create_dir_all(state.join("backups").join("active")).expect("create fixture");
            fs::write(state.join("journals").join("active.journal"), "version=1\n")
                .expect("write fixture");
            fs::write(state.join("backups").join("active").join("original.dat"), b"original")
                .expect("write fixture");
            let marker_path = state.join(marker);
            fs::create_dir_all(marker_path.parent().expect("parent")).expect("create fixture");
            fs::write(&marker_path, contents).expect("write marker");

            for options in [
                GcOptions {
                    keep: SAMPLE_KEEP_TWENTY,
                    max_bytes: Some(0),
                    max_age_days: None,
                    trash_retention_days: SAMPLE_TRASH_RETENTION_DAYS,
                    trash: true,
                    dry_run: true,
                },
                GcOptions {
                    keep: SAMPLE_KEEP_TWENTY,
                    max_bytes: None,
                    max_age_days: Some(0),
                    trash_retention_days: SAMPLE_TRASH_RETENTION_DAYS,
                    trash: true,
                    dry_run: true,
                },
            ]
            {
                let report = collect_gc_with(&root, &options).expect("collect");
                assert!(
                    !report.backups.iter().any(|path| path.ends_with("active")),
                    "{marker}: the protected transaction keeps its backups: {:?}",
                    report.backups
                );
            }
            fs::remove_dir_all(&root).expect("remove fixture");
        }
    }
}
