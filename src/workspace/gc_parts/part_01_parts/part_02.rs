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

fn to_unix(time: SystemTime) -> u64
{
    return time
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

fn modified_unix(path: &Path) -> u64
{
    return fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .map(to_unix)
        .unwrap_or(0);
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
        // A swap renames the current source aside before renaming the new one
        // into place; interrupted between the two, the replaced folder is the
        // mod's only copy, not debris.
        let swap_finished = mod_dir.join("source").exists();
        for candidate in inner.filter_map(|candidate| candidate.ok())
        {
            let path = candidate.path();
            let name = candidate.file_name().to_string_lossy().to_string();
            // Staging for an import (`.pending-source-`) and for a version
            // restore (`.pending-version-`) is never the mod's live copy.
            let transient = name.starts_with(".pending-source-")
                || name.starts_with(".pending-version-")
                || (name.starts_with(".replaced-source-") && swap_finished);
            if transient && is_older_than(&path, staging_age)
            {
                report.freed_bytes += path_size(&path);
                report.orphan_sources.push(path);
            }
        }
    }
}

/// Transactions that must not be garbage-collected: an active ephemeral run
/// (`.pending-runs/*.pending`) or a permanent install lock.
/// Runs the deploy history shows were prepared and never rolled back. They
/// are still in the game folder, and their journal and backups are the only
/// way to take them out again, whether or not a pending-run record names them:
/// a run prepared from the command line, or one whose cleanup failed, has
/// none. Paired by transaction id, the journal's file name, which does not
/// depend on how the journal path was typed.
/// Runs whose files are still in the game folder and can still be cleaned up:
/// prepared, never rolled back, with their journal in place.
pub(crate) fn applied_runs(game_root: &Path) -> Vec<String>
{
    let journals = state_directory(game_root).join("journals");
    return runs_still_applied(game_root)
        .into_iter()
        .filter(|txid| journals.join(format!("{txid}.journal")).is_file())
        .collect();
}

pub(crate) fn runs_still_applied(game_root: &Path) -> BTreeSet<String>
{
    let mut last_event: BTreeMap<String, String> = BTreeMap::new();
    for event in crate::planning::read_deploy_history(game_root)
    {
        let name = event.journal.rsplit('/').next().unwrap_or(&event.journal);
        let txid = name.strip_suffix(".journal").unwrap_or(name).to_string();
        last_event.insert(txid, event.kind);
    }
    return last_event
        .into_iter()
        .filter(|(_, kind)| kind == "prepared")
        .map(|(txid, _)| txid)
        .collect();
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
