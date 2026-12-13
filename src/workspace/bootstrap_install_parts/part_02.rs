
fn apply_one_file(
    game_root: &Path,
    file: &super::bootstrap_plan::PlannedBootstrapFile,
    backup: Option<&Path>,
) -> Result<String, AppError>
{
    if let Some(backup) = backup
    {
        copy_file_atomic(&file.destination, backup)?;
    }
    // Windows refuses to replace a read-only file, and a disc install's are;
    // the manifest records the attribute so uninstall gives it back.
    sa_mod_manager_file_system::clear_read_only(&file.destination)?;
    copy_file_atomic(&file.source, &file.destination)?;
    let identical = destination_is_identical(&file.source, &file.destination, game_root)?;
    if !identical
    {
        return Err(AppError::Tool(format!(
            "copy did not reproduce {}",
            file.destination.display()
        )));
    }
    return sha256_file(&file.destination);
}

/// Read every bootstrap install manifest and verify its recorded files. Used by
/// `bootstrap-status` and by doctor; never writes.
pub(crate) fn collect_bootstrap_installs(game_root: &Path) -> Vec<BootstrapInstallStatus>
{
    let folder = state_directory(game_root).join("bootstrap-installs");
    let Ok(entries) = fs::read_dir(&folder) else
    {
        return Vec::new();
    };
    let mut statuses = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json")
        {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else
        {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<BootstrapManifest>(&text) else
        {
            continue;
        };
        let mut files = Vec::new();
        let mut changed = 0usize;
        let mut missing = 0usize;
        for file in &manifest.files
        {
            let destination = PathBuf::from(&file.destination);
            let state = installed_file_state(file, &destination);
            match state.as_str()
            {
                "changed" => changed += 1,
                "missing" => missing += 1,
                _ =>
                {}
            }
            files.push(BootstrapInstalledFile {
                destination: file.destination.clone(),
                state,
            });
        }
        statuses.push(BootstrapInstallStatus {
            mod_id: manifest.mod_id,
            installed_unix: manifest.installed_unix,
            in_progress: manifest.in_progress,
            state: BootstrapState::from_in_progress(manifest.in_progress)
                .as_str()
                .to_string(),
            files,
            changed,
            missing,
        });
    }
    statuses.sort_by(|left, right| left.mod_id.cmp(&right.mod_id));
    return statuses;
}

fn installed_file_state(file: &BootstrapManifestFile, destination: &Path) -> String
{
    if !destination.exists()
    {
        return "missing".to_string();
    }
    let Some(expected) = &file.sha256 else
    {
        return "unchanged".to_string();
    };
    return match sha256_file(destination)
    {
        Ok(actual) if &actual == expected => "unchanged".to_string(),
        Ok(_) => "changed".to_string(),
        Err(_) => "missing".to_string(),
    };
}

/// Health of one recorded bootstrap install: whether its files are still the
/// bytes it wrote, missing, or changed by something else.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapInstallStatus
{
    pub(crate) mod_id: String,
    pub(crate) installed_unix: u64,
    /// The install never completed; `bootstrap-uninstall` restores what it
    /// can and clears the record.
    pub(crate) in_progress: bool,
    /// `installing` or `installed`; the same fact as `in_progress`, named.
    pub(crate) state: String,
    pub(crate) files: Vec<BootstrapInstalledFile>,
    pub(crate) changed: usize,
    pub(crate) missing: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapInstalledFile
{
    pub(crate) destination: String,
    /// `unchanged`, `changed` or `missing`.
    pub(crate) state: String,
}

/// The mod id owning each destination recorded by another bootstrap install.
/// Comparing case-folded paths prevents two providers from silently trading a
/// runtime file; the user must uninstall the recorded provider first.
fn recorded_destination_owners(state: &Path) -> BTreeMap<String, String>
{
    let folder = state.join("bootstrap-installs");
    let Ok(entries) = fs::read_dir(&folder) else
    {
        return BTreeMap::new();
    };
    let mut owners = BTreeMap::new();
    for entry in entries.flatten()
    {
        let Ok(text) = fs::read_to_string(entry.path()) else
        {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<BootstrapManifest>(&text) else
        {
            continue;
        };
        for file in &manifest.files
        {
            owners.insert(
                normalized_path(Path::new(&file.destination)),
                manifest.mod_id.clone(),
            );
        }
    }
    return owners;
}

fn normalized_path(path: &Path) -> String
{
    return path
        .display()
        .to_string()
        .replace('\\', "/")
        .to_ascii_lowercase();
}

/// Undo one row of an interrupted install. A file still holding the bytes the
/// install would have written is restored or removed; one the crash never
/// reached is left alone. Anything else refuses rather than guessing, exactly
/// like the completed-manifest path.
fn recover_interrupted_file(
    state: &Path,
    file: &BootstrapManifestFile,
    destination: &Path,
    dry_run: DryRun,
) -> Result<&'static str, AppError>
{
    let dry_run = dry_run.is_check();
    let Some(expected) = file.sha256.as_deref() else
    {
        return Ok("unchanged");
    };
    let destination_hash = if destination.exists()
    {
        Some(sha256_file(destination)?)
    }
    else
    {
        None
    };
    if let Some(relative_backup) = &file.backup
    {
        let Some(destination_hash) = destination_hash else
        {
            return Err(AppError::Usage(format!(
                "{} is missing since the install; refusing to guess a restore",
                file.destination
            )));
        };
        if destination_hash == expected
        {
            if !dry_run
            {
                restore_backup(file, destination, &state.join(relative_backup))?;
            }
            return Ok("restored");
        }
        let backup = state.join(relative_backup);
        if !backup.is_file()
        {
            return Ok("unchanged");
        }
        if sha256_file(&backup)? == destination_hash
        {
            return Ok("unchanged");
        }
        return Err(AppError::Usage(format!(
            "{} changed since the install; refusing to overwrite or remove it",
            file.destination
        )));
    }
    return match destination_hash
    {
        None => Ok("unchanged"),
        Some(hash) if hash == expected =>
        {
            if !dry_run
            {
                remove_installed(destination)?;
            }
            Ok("removed")
        }
        _ => Err(AppError::Usage(format!(
            "{} changed since the install; refusing to overwrite or remove it",
            file.destination
        ))),
    };
}

fn restore_backup(file: &BootstrapManifestFile, destination: &Path, backup: &Path) -> Result<(), AppError>
{
    sa_mod_manager_file_system::clear_read_only(destination)?;
    copy_file_atomic(backup, destination)?;
    if file.read_only
    {
        sa_mod_manager_file_system::mark_read_only(destination)?;
    }
    let _ = fs::remove_file(backup);
    return Ok(());
}

fn remove_installed(destination: &Path) -> Result<(), AppError>
{
    // A file marked read-only since the install is still the install's.
    sa_mod_manager_file_system::clear_read_only(destination)?;
    fs::remove_file(destination)?;
    return Ok(());
}

/// Whether a file carries the read-only attribute.
fn is_read_only(path: &Path) -> bool
{
    return fs::metadata(path).is_ok_and(|metadata| metadata.permissions().readonly());
}

fn ensure_unchanged_since_install(
    file: &BootstrapManifestFile,
    destination: &Path,
) -> Result<(), AppError>
{
    let Some(expected) = &file.sha256 else
    {
        return Ok(());
    };
    if !destination.exists()
    {
        return Err(AppError::Usage(format!(
            "{} is missing since the install; refusing to guess a restore",
            file.destination
        )));
    }
    let actual = sha256_file(destination)?;
    if &actual != expected
    {
        return Err(AppError::Usage(format!(
            "{} changed since the install; refusing to overwrite or remove it (expected {expected}, found {actual})",
            file.destination
        )));
    }
    return Ok(());
}

fn write_manifest(path: &Path, manifest: BootstrapManifest) -> Result<(), AppError>
{
    return super::transaction::Journal::new(path.to_path_buf())
        .write("bootstrap manifest", &manifest);
}

fn display_destination(game_root: &Path, destination: &Path) -> String
{
    return destination
        .strip_prefix(game_root)
        .unwrap_or(destination)
        .to_string_lossy()
        .replace('\\', "/");
}

fn state_relative(game_root: &Path, path: &Path) -> String
{
    return path
        .strip_prefix(state_directory(game_root))
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
}

/// Undo in-process work after a failed file, returning how many actions could
/// not be completed. Zero means every touched destination is back to its
/// previous state, so the in-progress manifest can be discarded.
fn undo_actions(undo: Vec<UndoAction>) -> usize
{
    let mut failures = 0usize;
    for action in undo.into_iter().rev()
    {
        match action
        {
            UndoAction::Remove(path) =>
            {
                if fs::remove_file(path).is_err()
                {
                    failures += 1;
                }
            }
            UndoAction::Restore { destination, backup, read_only } =>
            {
                let restored = fs::copy(&backup, &destination).is_ok()
                    && (!read_only || sa_mod_manager_file_system::mark_read_only(&destination).is_ok());
                if !restored
                {
                    failures += 1;
                }
            }
        }
    }
    return failures;
}

enum UndoAction
{
    Remove(PathBuf),
    Restore
    {
        destination: PathBuf,
        backup: PathBuf,
        read_only: bool,
    },
}

fn file_name(path: &Path) -> String
{
    return path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
}
