/// Move snapshot stores whose game root no longer exists into the backup
/// trash. Test fixtures and uninstalled games otherwise leave thousands of
/// tiny hash directories behind.
pub(crate) fn prune_orphan_state_backups() -> Result<usize, AppError>
{
    let base = state_backup_base();
    let games = base.join("games");
    let Ok(entries) = fs::read_dir(&games) else {
        return Ok(0);
    };
    let trash = base.join("trash").join("orphans");
    let mut moved = 0usize;
    for entry in entries.flatten()
    {
        if !entry.path().is_dir()
        {
            continue;
        }
        let root = manifest_game_root(&entry.path());
        let live = root
            .as_deref()
            .map(|root| Path::new(root).is_dir())
            .unwrap_or(false);
        if live
        {
            continue;
        }
        fs::create_dir_all(&trash)?;
        let name = entry.file_name().to_string_lossy().to_string();
        let destination = trash.join(format!("{name}-{}", unix_now()));
        fs::rename(entry.path(), destination)?;
        moved += 1;
    }
    return Ok(moved);
}

/// The game root recorded by any manifest inside a backup directory.
fn manifest_game_root(directory: &Path) -> Option<String>
{
    let children = fs::read_dir(directory).ok()?;
    for child in children.flatten()
    {
        let Ok(manifest) = read_manifest(&child.path()) else {
            continue;
        };
        if manifest.game_root.is_some()
        {
            return manifest.game_root;
        }
    }
    return None;
}

fn apply_manifest(
    target: StateBackupTarget<'_>,
    manifest: &StateBackupManifest,
) -> Result<usize, AppError>
{
    let mut restored = 0usize;
    for file in manifest.files.iter().filter(|file| is_restorable(target, file))
    {
        apply_file(target, file)?;
        restored += 1;
    }
    return Ok(restored);
}

/// Whether a snapshot's file is put back by a restore. A snapshot taken before
/// a path was excluded from backups can still hold it; such a file describes
/// the game folder or a live process, not a setting, and is left as it is.
fn is_restorable(target: StateBackupTarget<'_>, file: &StateBackupFile) -> bool
{
    let StateBackupTarget::Game(game_root) = target else {
        return true;
    };
    let Ok(destination) = game_snapshot_destination(game_root, file) else {
        return true;
    };
    let state = state_directory(game_root);
    let blocked_folder = destination
        .parent()
        .is_some_and(|parent| parent != state && is_blocked_directory(parent, &state));
    return !blocked_folder && !is_blocked_file(&destination, &state);
}

/// Put the state back to a snapshot after a failed restore: every file it
/// holds is written back (one that fails does not stop the rest), and the
/// files it does not hold, which the failed restore wrote, are removed.
fn return_to_snapshot(target: StateBackupTarget<'_>, id: &str)
{
    let snapshot = snapshot_directory(target, id);
    let manifest = match read_manifest(&snapshot)
    {
        Ok(manifest) => manifest,
        Err(err) =>
        {
            log_warn!("could not read the pre-restore snapshot {id}: {err}");
            return;
        }
    };
    for file in &manifest.files
    {
        if let Err(err) = apply_file(target, file)
        {
            log_warn!("could not return {} to the pre-restore snapshot {id}: {err}", file.path);
        }
    }
    if let Err(err) = remove_extras(target, &manifest, id)
    {
        log_warn!("could not remove files the failed restore wrote: {err}");
    }
}

fn remove_extras(
    target: StateBackupTarget<'_>,
    manifest: &StateBackupManifest,
    pre_restore_id: &str,
) -> Result<usize, AppError>
{
    let expected: BTreeSet<String> = manifest
        .files
        .iter()
        .map(|file| format!("{}:{}", file.scope, file.path))
        .collect();
    let current = plan_files(target)?;
    let extras: Vec<&PlannedFile> = current
        .iter()
        .filter(|file| !expected.contains(&format!("{}:{}", file.scope, file.path)))
        .collect();
    match target
    {
        StateBackupTarget::Game(game_root) =>
        {
            let paths: Vec<PathBuf> = extras.iter().map(|file| file.source.clone()).collect();
            super::trash::move_paths_to_trash(game_root, "state-restore", &paths)?;
        }
        StateBackupTarget::Global =>
        {
            let removed = scope_root(target).join("removed").join(pre_restore_id);
            for extra in &extras
            {
                let destination = removed.join(&extra.path);
                if let Some(parent) = destination.parent()
                {
                    fs::create_dir_all(parent)?;
                }
                fs::rename(&extra.source, &destination)?;
            }
        }
    }
    return Ok(extras.len());
}

fn plan_files(target: StateBackupTarget<'_>) -> Result<Vec<PlannedFile>, AppError>
{
    let mut files = Vec::new();
    match target
    {
        StateBackupTarget::Game(game_root) =>
        {
            let state = state_directory(game_root);
            if state.is_dir()
            {
                collect_state_files(game_root, &state, &mut files)?;
            }
        }
        StateBackupTarget::Global =>
        {
            for (name, path) in global_paths()
            {
                if path.is_file()
                {
                    let hash = sha256_file(&path)?;
                    files.push(PlannedFile {
                        scope: "global".to_string(),
                        path: name,
                        size: fs::metadata(&path)?.len(),
                        source: path,
                        sha256: hash,
                    });
                }
            }
        }
    }
    return Ok(files);
}

fn collect_state_files(
    game_root: &Path,
    state: &Path,
    files: &mut Vec<PlannedFile>,
) -> Result<(), AppError>
{
    let mut stack = vec![state.to_path_buf()];
    while let Some(directory) = stack.pop()
    {
        let entries = fs::read_dir(&directory)?;
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.file_type().is_symlink()
            {
                continue;
            }
            if metadata.is_dir()
            {
                push_unblocked_directory(&mut stack, &path, state);
                continue;
            }
            if !metadata.is_file() || is_blocked_file(&path, state)
            {
                continue;
            }
            let relative = path
                .strip_prefix(game_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            files.push(PlannedFile {
                scope: "game".to_string(),
                path: relative,
                size: metadata.len(),
                source: path.clone(),
                sha256: sha256_file(&path)?,
            });
        }
    }
    return Ok(());
}

/// Queue a directory for the state walk unless a blocked subtree owns it.
fn push_unblocked_directory(stack: &mut Vec<PathBuf>, path: &Path, state: &Path)
{
    if !is_blocked_directory(path, state)
    {
        stack.push(path.to_path_buf());
    }
}

fn scope_root(target: StateBackupTarget<'_>) -> PathBuf
{
    let base = state_backup_base();
    return match target
    {
        StateBackupTarget::Game(game_root) => base.join("games").join(game_root_key(game_root)),
        StateBackupTarget::Global => base.join("global"),
    };
}

fn ensure_restore_allowed(game_root: &Path) -> Result<(), AppError>
{
    if crate::workspace::active_session(game_root).is_some()
    {
        return Err(AppError::Usage(
            "a managed save session is active; finish or recover it before restoring state"
                .to_string(),
        ));
    }
    let state = state_directory(game_root);
    let pending = state.join("pending-runs");
    if fs::read_dir(&pending)
        .map(|entries| entries.flatten().next().is_some())
        .unwrap_or(false)
    {
        return Err(AppError::Usage(
            "a pending game run exists; clean it up before restoring state".to_string(),
        ));
    }
    // A run prepared from the command line is in the game folder just the
    // same. Restoring would put back a deploy history without its record, and
    // gc would then prune the journal and backups its cleanup needs.
    let applied = super::gc::applied_runs(game_root);
    if !applied.is_empty()
    {
        return Err(AppError::Usage(format!(
            "a run is still applied to the game folder ({}); clean it up with `cleanup-run` before restoring state",
            applied.join(", ")
        )));
    }
    if let Some(interrupted) = crate::planning::interrupted_install(game_root)?
    {
        return Err(AppError::Usage(format!(
            "a permanent install ({}) was interrupted; run `recover` before restoring state",
            interrupted.txid
        )));
    }
    let deployments = state.join("deployments");
    if let Ok(entries) = fs::read_dir(&deployments)
    {
        for entry in entries.flatten()
        {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".building-")
            {
                return Err(AppError::Usage(
                    "an environment build is in progress; wait for it before restoring state"
                        .to_string(),
                ));
            }
        }
    }
    let batches = state.join("update").join("batches");
    if let Ok(entries) = fs::read_dir(&batches)
    {
        for entry in entries.flatten()
        {
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let status = value.get("status").and_then(serde_json::Value::as_str);
            if matches!(
                status,
                Some("running" | "applying" | "rollback-running")
            )
            {
                return Err(AppError::Usage(
                    "an update batch is in progress; finish or roll it back before restoring state"
                        .to_string(),
                ));
            }
        }
    }
    return Ok(());
}

fn is_blocked_directory(path: &Path, state: &Path) -> bool
{
    let Ok(relative) = path.strip_prefix(state) else {
        return true;
    };
    let relative = relative.to_string_lossy().replace('\\', "/");
    let mut parts = relative.split('/');
    let first = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    if matches!(
        first,
        "library"
            | "backups"
            | "backup-store"
            | "base-backups"
            | "bootstrap-backups"
            // What bootstrap-install put into the game folder: like a
            // journal, it describes the game, not a choice to roll back.
            | "bootstrap-installs"
            | "deployments"
            | "trash"
            | "save-backups"
            | "sessions"
            | "journals"
            | "pending-runs"
            | "cache"
            | "logs"
            | "tmp"
            | "staging"
            | "vfs-overwrite"
            | "state-backups"
            | "downloads"
    )
    {
        return true;
    }
    if first == "save-sets" && second == "objects"
    {
        return true;
    }
    if first == "update" && matches!(second, "cache" | "detections" | "checks" | "downloads")
    {
        return true;
    }
    return false;
}
