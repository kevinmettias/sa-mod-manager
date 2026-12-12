fn is_blocked_file(path: &Path, state: &Path) -> bool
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

/// A per-account Steam launch-option record's file name. A snapshot of one
/// is restorable even after the account's current record is gone.
fn is_steam_account_record_name(name: &str) -> bool
{
    return name
        .strip_prefix(super::steam_intercept::STEAM_RECORD_PREFIX)
        .and_then(|rest| rest.strip_suffix(".json"))
        .is_some_and(|account| !account.is_empty() && account == safe_name(account));
}
