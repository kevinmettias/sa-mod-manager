use crate::prelude::*;
use std::time::{Duration, SystemTime};

/// Default number of recent transaction journals (and their backups) to keep.
pub(crate) const DEFAULT_GC_KEEP: usize = 20;
/// Transient staging/orphan folders younger than this are left alone, so an
/// in-progress import or analysis is never pulled out from under itself.
const MIN_TRANSIENT_AGE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Clone, Debug, Default)]
pub(crate) struct GcReport
{
    pub(crate) journals: Vec<PathBuf>,
    pub(crate) backups: Vec<PathBuf>,
    pub(crate) staging: Vec<PathBuf>,
    pub(crate) orphan_sources: Vec<PathBuf>,
    pub(crate) freed_bytes: u64,
}

impl GcReport
{
    pub(crate) fn is_empty(&self) -> bool
    {
        return self.journals.is_empty()
            && self.backups.is_empty()
            && self.staging.is_empty()
            && self.orphan_sources.is_empty();
    }

    pub(crate) fn summary(&self) -> String
    {
        return format!(
            "{} journal(s), {} backup set(s), {} staging folder(s), {} orphan source folder(s); {} freed",
            self.journals.len(),
            self.backups.len(),
            self.staging.len(),
            self.orphan_sources.len(),
            human_bytes(self.freed_bytes)
        );
    }
}

/// Compute what `gc` would remove. Read-only: nothing is deleted until
/// [`run_gc`] is called.
pub(crate) fn collect_gc(game_root: &Path, keep: usize) -> Result<GcReport, AppError>
{
    let state = state_directory(game_root);
    let mut report = GcReport::default();

    let protected = protected_txids(&state)?;
    let mut journals = journals_by_age(&state)?;
    // Keep the newest `keep` transactions (and never a protected/active one).
    let mut kept = 0usize;
    for (path, txid) in journals.drain(..)
    {
        if protected.contains(&txid) || kept < keep
        {
            if !protected.contains(&txid)
            {
                kept += 1;
            }
            continue;
        }
        report.freed_bytes += path_size(&path);
        report.journals.push(path);
    }

    // Backups: remove those belonging to a removed journal, plus orphan backups
    // that no journal references at all (safe: without a journal they cannot be
    // rolled back).
    let remaining: BTreeSet<String> = journals_by_age(&state)?
        .into_iter()
        .map(|(_, txid)| txid)
        .collect();
    let backups_root = state.join("backups");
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
            let removed_journal = report
                .journals
                .iter()
                .filter_map(|journal| journal.file_stem())
                .filter_map(OsStr::to_str)
                .any(|stem| stem == name);
            let orphan = !remaining.contains(&name)
                && !report
                    .journals
                    .iter()
                    .filter_map(|journal| journal.file_stem())
                    .filter_map(OsStr::to_str)
                    .any(|stem| stem == name);
            if removed_journal || orphan
            {
                report.freed_bytes += path_size(&path);
                report.backups.push(path);
            }
        }
    }

    // Staging folders are transient by definition; only old ones are removed.
    let staging_root = state.join("staging");
    if let Ok(entries) = fs::read_dir(&staging_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if path.is_dir() && is_older_than(&path, MIN_TRANSIENT_AGE)
            {
                report.freed_bytes += path_size(&path);
                report.staging.push(path);
            }
        }
    }

    // Failed/stale import and replacement folders inside the library.
    let library_root = state.join("library");
    if let Ok(entries) = fs::read_dir(&library_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let mod_dir = entry.path();
            if !mod_dir.is_dir()
            {
                continue;
            }
            if let Ok(inner) = fs::read_dir(&mod_dir)
            {
                for candidate in inner.filter_map(|candidate| candidate.ok())
                {
                    let path = candidate.path();
                    let name = candidate.file_name().to_string_lossy().to_string();
                    let transient = name.starts_with(".pending-source-")
                        || name.starts_with(".replaced-source-");
                    if transient && is_older_than(&path, MIN_TRANSIENT_AGE)
                    {
                        report.freed_bytes += path_size(&path);
                        report.orphan_sources.push(path);
                    }
                }
            }
        }
    }

    return Ok(report);
}

/// Apply [`collect_gc`]. `dry_run` computes the same report without deleting.
pub(crate) fn run_gc(game_root: &Path, keep: usize, dry_run: bool) -> Result<GcReport, AppError>
{
    let report = collect_gc(game_root, keep)?;
    if dry_run
    {
        return Ok(report);
    }
    for path in report
        .journals
        .iter()
        .chain(report.backups.iter())
        .chain(report.staging.iter())
        .chain(report.orphan_sources.iter())
    {
        remove_path(path)?;
    }
    return Ok(report);
}

fn journals_by_age(state: &Path) -> Result<Vec<(PathBuf, String)>, AppError>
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
    journals.sort_by(|left, right| right.0.cmp(&left.0));
    return Ok(journals
        .into_iter()
        .map(|(_, path, txid)| (path, txid))
        .collect());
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
                for line in text.lines()
                {
                    if let Some(value) = line.strip_prefix("journal=")
                    {
                        if let Some(stem) = Path::new(value)
                            .file_stem()
                            .and_then(OsStr::to_str)
                        {
                            protected.insert(stem.to_string());
                        }
                    }
                }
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

    #[test]
    fn keeps_newest_transactions_and_removes_older_backups()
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
        for txid in ["old", "middle", "new"]
        {
            fs::write(journals.join(format!("{txid}.journal")), "version=1\n")
                .expect("write fixture");
            fs::create_dir_all(backups.join(txid)).expect("create fixture");
            fs::write(backups.join(txid).join("file.bin"), b"data").expect("write fixture");
        }

        let report = collect_gc(&root, 1).expect("collect");
        assert_eq!(report.journals.len(), 2, "only the newest is kept");
        assert!(report.backups.len() >= 2);

        run_gc(&root, 1, false).expect("run gc");
        assert!(journals.join("new.journal").exists());
        assert!(!journals.join("old.journal").exists());
        assert!(backups.join("new").exists());
        assert!(!backups.join("old").exists());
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
}
