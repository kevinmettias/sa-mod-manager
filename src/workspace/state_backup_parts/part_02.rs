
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
        .is_some_and(|parent| parent != state && blocked_directory(parent, &state));
    return !blocked_folder && !blocked_file(&destination, &state);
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
            if !metadata.is_file() || blocked_file(&path, state)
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
    if !blocked_directory(path, state)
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

fn blocked_directory(path: &Path, state: &Path) -> bool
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

fn blocked_file(path: &Path, state: &Path) -> bool
{
    let Ok(relative) = path.strip_prefix(state) else {
        return true;
    };
    let name = relative
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    // Lock files (run.lock, install.lock, save.lock) coordinate live processes;
    // they are never control state. Restoring one would resurrect a lock (an
    // install.lock blocks every install as "unrecovered"), and a held run.lock
    // cannot even be read on Windows.
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if name.ends_with(".log")
        || name.ends_with(".tmp")
        || name.ends_with(".lock")
        || name.contains(".staging-")
        || name.contains(".sa-tmp")
    {
        return true;
    }
    return false;
}

fn apply_file(target: StateBackupTarget<'_>, file: &StateBackupFile) -> Result<(), AppError>
{
    let object = object_store(target).object_path(&file.sha256);
    let destination = destination_for(target, file)?;
    if let Some(parent) = destination.parent()
    {
        fs::create_dir_all(parent)?;
    }
    copy_file_atomic(&object, &destination)?;
    return Ok(());
}

fn destination_for(
    target: StateBackupTarget<'_>,
    file: &StateBackupFile,
) -> Result<PathBuf, AppError>
{
    return match target
    {
        StateBackupTarget::Game(game_root) => game_snapshot_destination(game_root, file),
        StateBackupTarget::Global => global_snapshot_destination(file),
    };
}

/// Resolve a backup entry inside the global state folder.
fn global_snapshot_destination(file: &StateBackupFile) -> Result<PathBuf, AppError>
{
    if file.scope != "global"
    {
        return Err(AppError::Usage(format!(
            "state backup entry {} has scope {} in a global snapshot",
            file.path, file.scope
        )));
    }
    let listed = global_paths()
        .into_iter()
        .find(|(name, _)| name == &file.path)
        .map(|(_, path)| path);
    // A per-account Steam record is listed only while it exists; a snapshot of
    // one goes back beside the others.
    let path = listed.or_else(|| {
        return is_steam_account_record_name(&file.path)
            .then(global_state_base)
            .flatten()
            .map(|base| base.join(&file.path));
    });
    let Some(path) = path else {
        return Err(AppError::Usage(format!(
            "unknown global state file in backup: {}",
            file.path
        )));
    };
    return Ok(path);
}

/// Resolve a backup entry inside a game snapshot, refusing escapes.
fn game_snapshot_destination(
    game_root: &Path,
    file: &StateBackupFile,
) -> Result<PathBuf, AppError>
{
    if file.scope != "game"
    {
        return Err(AppError::Usage(format!(
            "state backup entry {} has scope {} in a game snapshot",
            file.path, file.scope
        )));
    }
    let relative = Path::new(&file.path);
    if !crate::reporting::is_contained_relative_path(&file.path)
    {
        return Err(AppError::Usage(format!(
            "state backup path escapes the game root: {}",
            file.path
        )));
    }
    return Ok(game_root.join(relative));
}

/// The folder holding the manager's global state files.
fn global_state_base() -> Option<PathBuf>
{
    return crate::settings::config_file_path()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .or_else(|| {
            env::var_os("APPDATA")
                .map(PathBuf::from)
                .map(|base| base.join("sa-mod-manager"))
        });
}

fn global_paths() -> Vec<(String, PathBuf)>
{
    let mut paths = Vec::new();
    if let Some(path) = crate::settings::config_file_path()
    {
        paths.push(("config.json".to_string(), path));
    }
    if let Some(path) = super::instances::instance_registry_path()
    {
        paths.push(("instances.json".to_string(), path));
    }
    if let Some(base) = global_state_base()
    {
        for name in [
            "steam-launch-options.json",
            "ui-state.json",
            "executables.json",
        ]
        {
            paths.push((name.to_string(), base.join(name)));
        }
        // One Steam launch-option record per account, beside the shared one.
        push_steam_account_records(&base, &mut paths);
    }
    return paths;
}

/// Add each per-account Steam launch-option record beside the shared one.
fn push_steam_account_records(base: &Path, paths: &mut Vec<(String, PathBuf)>)
{
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if is_steam_account_record_name(&name)
        {
            paths.push((name, entry.path()));
        }
    }
}

/// A per-account Steam launch-option record's file name. A snapshot of one
/// is restorable even after the account's current record is gone.
fn is_steam_account_record_name(name: &str) -> bool
{
    return name
        .strip_prefix(super::steam_intercept::STEAM_RECORD_PREFIX)
        .and_then(|rest| rest.strip_suffix(".json"))
        .is_some_and(|account| !account.is_empty() && account == safe_name(account));
}

fn state_backup_base() -> PathBuf
{
    if let Ok(value) = env::var("SA_MOD_MANAGER_STATE_BACKUP_ROOT")
        && !value.trim().is_empty()
    {
        return PathBuf::from(value);
    }
    #[cfg(test)]
    {
        // Unit tests create throwaway game roots constantly; never write their
        // snapshots into the user's real backup store, and leave no folder
        // behind once the process exits.
        let root = env::temp_dir().join(format!(
            "samm-state-backups-unit-{}",
            std::process::id()
        ));
        crate::test_support::remove_at_exit(&root);
        return root;
    }
    #[cfg(not(test))]
    return env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("sa-mod-manager")
        .join("state-backups");
}
