/// Fixture values: the bootstrap uninstall under judgment is what this names.
#[cfg(test)]
const SAMPLE_ACTION_COUNT: usize = 2;
use crate::prelude::{
    AppError, BTreeMap, Deserialize, DryRun, Path, PathBuf, Serialize, acquire_run_lock,
    copy_file_atomic, destination_is_identical, fs, read_mod_config_json, safe_name, sha256_file,
    state_directory, unix_now,
};

/// One file the install command touched, or would touch in a dry run.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapInstallAction
{
    pub(crate) destination: String,
    /// `copied`, `overwritten`, `unchanged`, `removed` or `restored`.
    pub(crate) action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) backup: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapInstallReport
{
    pub(crate) mod_id: String,
    pub(crate) dry_run: bool,
    pub(crate) actions: Vec<BootstrapInstallAction>,
    /// Files deliberately not installed (the game executable or launcher).
    pub(crate) skipped: Vec<String>,
}

/// The manifest's durable phase. `in_progress` is kept as the on-disk field
/// for older manifests; the type makes the two phases explicit at call sites.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BootstrapState
{
    Installing,
    Installed,
}

impl BootstrapState
{
    fn from_in_progress(in_progress: bool) -> Self
    {
        return if in_progress
        {
            Self::Installing
        }
        else
        {
            Self::Installed
        };
    }

    fn in_progress(self) -> bool
    {
        return self == Self::Installing;
    }

    fn as_str(self) -> &'static str
    {
        return match self
        {
            Self::Installing => "installing",
            Self::Installed => "installed",
        };
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct BootstrapManifest
{
    version: u32,
    mod_id: String,
    installed_unix: u64,
    /// Written before the first file is touched and cleared only after every
    /// file is in place, so a crash mid-install leaves a recoverable record.
    #[serde(default)]
    in_progress: bool,
    files: Vec<BootstrapManifestFile>,
}

#[derive(Clone, Serialize, Deserialize)]
struct BootstrapManifestFile
{
    destination: String,
    /// `copied` or `unchanged` at install time.
    action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    backup: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sha256: Option<String>,
}

/// Install one mod's bootstrap roots as a persistent, reversible runtime layer.
/// The command owns only what it writes: existing destinations are backed up,
/// the game executable is never touched, and uninstall restores or removes the
/// exact files it recorded.
pub(crate) fn install_bootstrap(
    game_root: &Path,
    mod_id: &str,
    dry_run: DryRun,
) -> Result<BootstrapInstallReport, AppError>
{
    let dry_run = dry_run.is_check();
    let id = safe_name(mod_id);
    let _run_lock = acquire_run_lock(game_root)?;
    let state = state_directory(game_root);
    let manifest_path = state.join("bootstrap-installs").join(format!("{id}.json"));
    if manifest_path.exists()
    {
        return Err(AppError::Usage(format!(
            "bootstrap install `{id}` already exists; run bootstrap-uninstall first"
        )));
    }
    let config_path = state.join("mods").join(&id).join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let mut skipped = Vec::new();
    let mut planned = Vec::new();
    for file in super::bootstrap_plan::plan_bootstrap_files(
        game_root,
        &id,
        &config,
        &BTreeMap::new(),
    )?
    {
        if file.installable
        {
            planned.push(file);
        }
        else
        {
            skipped.push(file.destination.display().to_string());
        }
    }
    if planned.is_empty()
    {
        return Err(AppError::Usage(format!(
            "mod `{id}` has no bootstrap roots to install"
        )));
    }
    let owners = recorded_destination_owners(&state);
    for file in &planned
    {
        if let Some(owner) = owners.get(&normalized_path(&file.destination))
        {
            return Err(AppError::Usage(format!(
                "{} is owned by bootstrap install `{owner}`; uninstall it before installing `{id}`",
                display_destination(game_root, &file.destination)
            )));
        }
    }
    let mut report = BootstrapInstallReport {
        mod_id: id.clone(),
        dry_run,
        actions: Vec::new(),
        skipped,
    };
    let planned_backups = planned_backup_paths(&state, &id, &planned);
    if !dry_run
    {
        // Record every destination and the bytes it will hold *before* the
        // first mutation. A crash then leaves an in-progress manifest that
        // `bootstrap-uninstall` can use to restore the originals; without it a
        // partial install would be invisible.
        write_manifest(
            &manifest_path,
            BootstrapManifest {
                version: 1,
                mod_id: id.clone(),
                installed_unix: unix_now(),
                in_progress: true,
                files: planned_manifest_files(game_root, &planned, &planned_backups)?,
            },
        )?;
    }
    let mut manifest_files = Vec::new();
    let mut undo: Vec<UndoAction> = Vec::new();
    for (index, file) in planned.iter().enumerate()
    {
        let destination_text = display_destination(game_root, &file.destination);
        let exists = file.destination.exists();
        let identical = exists
            && destination_is_identical(&file.source, &file.destination, game_root)?;
        if identical
        {
            report.actions.push(BootstrapInstallAction {
                destination: destination_text,
                action: "unchanged".to_string(),
                backup: None,
            });
            manifest_files.push(BootstrapManifestFile {
                destination: file.destination.display().to_string(),
                action: "unchanged".to_string(),
                backup: None,
                sha256: Some(sha256_file(&file.destination)?),
            });
            continue;
        }
        let backup = planned_backups.get(index).cloned().flatten();
        if dry_run
        {
            report.actions.push(BootstrapInstallAction {
                destination: destination_text,
                action: if exists { "overwritten" } else { "copied" }.to_string(),
                backup: backup
                    .as_ref()
                    .map(|path| state_relative(game_root, path)),
            });
            continue;
        }
        let result = apply_one_file(game_root, file, backup.as_deref());
        let installed_hash = match result
        {
            Ok(hash) => hash,
            Err(err) =>
            {
                let failures = undo_actions(undo);
                if failures == 0
                {
                    let _ = fs::remove_file(&manifest_path);
                    let _ = fs::remove_dir_all(state.join("bootstrap-backups").join(&id));
                    return Err(err);
                }
                return Err(err.context(format!(
                    "bootstrap install `{id}` is partially applied and {} file(s) could not be restored; run `bootstrap-uninstall {id}` to recover",
                    failures
                )));
            }
        };
        undo.push(match backup.clone()
        {
            Some(backup) => UndoAction::Restore {
                destination: file.destination.clone(),
                backup,
            },
            None => UndoAction::Remove(file.destination.clone()),
        });
        report.actions.push(BootstrapInstallAction {
            destination: destination_text,
            action: if exists { "overwritten" } else { "copied" }.to_string(),
            backup: backup
                .as_ref()
                .map(|path| state_relative(game_root, path)),
        });
        manifest_files.push(BootstrapManifestFile {
            destination: file.destination.display().to_string(),
            action: if exists { "overwritten" } else { "copied" }.to_string(),
            backup: backup.map(|path| state_relative(game_root, &path)),
            sha256: Some(installed_hash),
        });
    }
    if dry_run
    {
        return Ok(report);
    }
    write_manifest(
        &manifest_path,
        BootstrapManifest {
            version: 1,
            mod_id: id,
            installed_unix: unix_now(),
            in_progress: false,
            files: manifest_files,
        },
    )?;
    return Ok(report);
}

/// The backup path each planned file would use, or `None` when the
/// destination does not exist yet. Shared by the in-progress manifest and the
/// install loop so both name the same file.
fn planned_backup_paths(
    state: &Path,
    id: &str,
    planned: &[super::bootstrap_plan::PlannedBootstrapFile],
) -> Vec<Option<PathBuf>>
{
    let mut backups = Vec::new();
    for (index, file) in planned.iter().enumerate()
    {
        let backup = if file.destination.exists()
        {
            Some(
                state
                    .join("bootstrap-backups")
                    .join(id)
                    .join(format!("{index}-{}", file_name(&file.destination))),
            )
        }
        else
        {
            None
        };
        backups.push(backup);
    }
    return backups;
}

/// The manifest rows to write before the first mutation. Every changed
/// destination records the bytes it should hold afterwards, so recovery can
/// tell an applied file from one the crash never reached.
fn planned_manifest_files(
    game_root: &Path,
    planned: &[super::bootstrap_plan::PlannedBootstrapFile],
    backups: &[Option<PathBuf>],
) -> Result<Vec<BootstrapManifestFile>, AppError>
{
    let mut files = Vec::new();
    for (file, backup) in planned.iter().zip(backups)
    {
        let exists = file.destination.exists();
        let identical = exists
            && destination_is_identical(&file.source, &file.destination, game_root)?;
        let action = if identical
        {
            "unchanged"
        }
        else if exists
        {
            "overwritten"
        }
        else
        {
            "copied"
        };
        let sha256 = if identical
        {
            sha256_file(&file.destination)?
        }
        else
        {
            sha256_file(&file.source)?
        };
        files.push(BootstrapManifestFile {
            destination: file.destination.display().to_string(),
            action: action.to_string(),
            backup: backup
                .as_ref()
                .map(|path| state_relative(game_root, path)),
            sha256: Some(sha256),
        });
    }
    return Ok(files);
}

/// Undo one bootstrap install: restore backed-up originals, remove files it
/// created, and leave anything changed since the install untouched.
pub(crate) fn uninstall_bootstrap(
    game_root: &Path,
    mod_id: &str,
    dry_run: DryRun,
) -> Result<BootstrapInstallReport, AppError>
{
    let dry_run = dry_run.is_check();
    let id = safe_name(mod_id);
    let _run_lock = acquire_run_lock(game_root)?;
    let state = state_directory(game_root);
    let manifest_path = state.join("bootstrap-installs").join(format!("{id}.json"));
    let journal = super::transaction::Journal::new(manifest_path.clone());
    let mut manifest: BootstrapManifest = journal
        .read("bootstrap manifest")?
        .ok_or_else(|| {
            AppError::Usage(format!(
                "no bootstrap install `{id}` at {}",
                manifest_path.display()
            ))
        })?;
    if manifest.mod_id != id
    {
        return Err(AppError::Usage(format!(
            "bootstrap manifest names `{}`, not `{id}`",
            manifest.mod_id
        )));
    }
    let mut report = BootstrapInstallReport {
        mod_id: id.clone(),
        dry_run,
        actions: Vec::new(),
        skipped: Vec::new(),
    };
    if !dry_run
    {
        // An uninstall is a mutation like the install: mark the record as a
        // bootstrap operation in progress first, so a crash leaves the same
        // recoverable state and a rerun finishes the remaining files.
        manifest.in_progress = BootstrapState::Installing.in_progress();
        write_manifest(&manifest_path, manifest.clone())?;
    }
    let install_state = BootstrapState::from_in_progress(manifest.in_progress);
    for file in &manifest.files
    {
        if file.action == "unchanged"
        {
            report.actions.push(BootstrapInstallAction {
                destination: file.destination.clone(),
                action: "unchanged".to_string(),
                backup: None,
            });
            continue;
        }
        let destination = PathBuf::from(&file.destination);
        if install_state == BootstrapState::Installing
        {
            let action = recover_interrupted_file(
                &state,
                file,
                &destination,
                DryRun::from_dry_run(dry_run),
            )?;
            report.actions.push(BootstrapInstallAction {
                destination: display_destination(game_root, &destination),
                action: action.to_string(),
                backup: file.backup.clone(),
            });
            continue;
        }
        ensure_unchanged_since_install(file, &destination)?;
        let action = if file.backup.is_some()
        {
            "restored"
        }
        else
        {
            "removed"
        };
        report.actions.push(BootstrapInstallAction {
            destination: display_destination(game_root, &destination),
            action: action.to_string(),
            backup: file.backup.clone(),
        });
        if dry_run
        {
            continue;
        }
        match &file.backup
        {
            Some(relative_backup) => restore_backup(&destination, &state.join(relative_backup))?,
            None => remove_installed(&destination)?,
        }
    }
    if dry_run
    {
        return Ok(report);
    }
    fs::remove_file(&manifest_path)?;
    let _ = fs::remove_dir_all(state.join("bootstrap-backups").join(&id));
    return Ok(report);
}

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

fn restore_backup(destination: &Path, backup: &Path) -> Result<(), AppError>
{
    copy_file_atomic(backup, destination)?;
    let _ = fs::remove_file(backup);
    return Ok(());
}

fn remove_installed(destination: &Path) -> Result<(), AppError>
{
    fs::remove_file(destination)?;
    return Ok(());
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
                restore_backup(destination, &state.join(relative_backup))?;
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

fn file_name(path: &Path) -> String
{
    return path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
}

enum UndoAction
{
    Remove(PathBuf),
    Restore
    {
        destination: PathBuf,
        backup: PathBuf,
    },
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
            UndoAction::Restore { destination, backup } =>
            {
                if fs::copy(backup, destination).is_err()
                {
                    failures += 1;
                }
            }
        }
    }
    return failures;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::remove_fixture_tree;
    use std::env;


    fn fixture(name: &str) -> (PathBuf, PathBuf)
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-install-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("source")).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).expect("create fixture");
        fs::write(
            state.join("mods").join("m").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        return (root, source);
    }

    #[test]
    fn installs_and_uninstalls_a_new_runtime_file()
    {
        let (root, source) = fixture("new");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        let install = install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        assert_eq!(install.actions.len(), 1);
        assert_eq!(install.actions[0].action, "copied");
        assert_eq!(fs::read(root.join("loader.asi")).expect("read dest"), b"loader");
        assert!(state_directory(&root)
            .join("bootstrap-installs")
            .join("m.json")
            .is_file());

        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).expect("uninstall");
        assert_eq!(uninstall.actions[0].action, "removed");
        assert!(!root.join("loader.asi").exists());
        assert!(!state_directory(&root)
            .join("bootstrap-installs")
            .join("m.json")
            .exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn restores_an_overwritten_destination()
    {
        let (root, source) = fixture("restore");
        fs::write(source.join("d3d9.dll"), b"new").expect("write fixture");
        fs::write(root.join("d3d9.dll"), b"original").expect("write fixture");
        let install = install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        assert_eq!(install.actions[0].action, "overwritten");
        assert!(install.actions[0].backup.is_some());
        assert_eq!(fs::read(root.join("d3d9.dll")).expect("read dest"), b"new");

        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).expect("uninstall");
        assert_eq!(uninstall.actions[0].action, "restored");
        assert_eq!(
            fs::read(root.join("d3d9.dll")).expect("read restored"),
            b"original"
        );
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_read_only_source_file_can_still_be_uninstalled()
    {
        // Archives (7z, rar) and copied folders can carry the read-only
        // attribute. Deploying such a file must not leave a destination the
        // manager can no longer remove or restore its original over.
        let (root, source) = fixture("read-only-source");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        fs::write(source.join("d3d9.dll"), b"new").expect("write fixture");
        fs::write(root.join("d3d9.dll"), b"original").expect("write fixture");
        for name in ["loader.asi", "d3d9.dll"]
        {
            let path = source.join(name);
            let mut permissions = fs::metadata(&path).expect("read fixture").permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&path, permissions).expect("mark fixture read-only");
        }

        install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        assert_eq!(fs::read(root.join("loader.asi")).expect("read dest"), b"loader");
        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply)
            .expect("the manager can undo its own deployment of a read-only source");

        assert!(!root.join("loader.asi").exists(), "the new file is removed");
        assert_eq!(
            fs::read(root.join("d3d9.dll")).expect("read restored"),
            b"original",
            "the overwritten original is restored"
        );
        assert_eq!(uninstall.actions.len(), SAMPLE_ACTION_COUNT);
        remove_fixture_tree(&root);
    }

    #[test]
    fn refuses_to_remove_a_file_changed_after_install()
    {
        let (root, source) = fixture("changed");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        fs::write(root.join("loader.asi"), b"tampered").expect("write fixture");
        let error = uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("changed file");
        assert!(error.to_string().contains("changed since the install"));
        assert_eq!(
            fs::read(root.join("loader.asi")).expect("read tampered"),
            b"tampered"
        );
        remove_fixture_tree(&root);
    }

    #[test]
    fn skips_the_game_executable_and_keeps_identical_files()
    {
        let (root, source) = fixture("identical");
        fs::write(source.join("gta_sa.exe"), b"bundled exe").expect("write fixture");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        fs::write(root.join("loader.asi"), b"loader").expect("write fixture");
        let install = install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        assert_eq!(install.skipped.len(), 1, "the game executable is skipped");
        assert_eq!(install.actions.len(), 1);
        assert_eq!(install.actions[0].action, "unchanged");
        assert_eq!(fs::read(root.join("gta_sa.exe")).expect("read exe"), b"exe");

        uninstall_bootstrap(&root, "m", DryRun::Apply).expect("uninstall");
        assert_eq!(
            fs::read(root.join("loader.asi")).expect("read unchanged"),
            b"loader"
        );
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_interrupted_install_is_recoverable_and_leaves_unapplied_files_alone()
    {
        let (root, source) = fixture("interrupted");
        fs::write(source.join("a.asi"), b"new-a").expect("write fixture");
        fs::write(source.join("d3d9.dll"), b"new-d3d").expect("write fixture");
        fs::write(root.join("d3d9.dll"), b"original").expect("write fixture");
        let state = state_directory(&root);
        // Simulate a crash: the overwrite landed and its backup exists, while
        // the new file was never copied.
        fs::write(root.join("d3d9.dll"), b"new-d3d").expect("write fixture");
        let backup = state.join("bootstrap-backups").join("m").join("1-d3d9.dll");
        fs::create_dir_all(backup.parent().expect("parent")).expect("create fixture");
        fs::write(&backup, b"original").expect("write fixture");
        let manifest = BootstrapManifest {
            version: 1,
            mod_id: "m".to_string(),
            installed_unix: unix_now(),
            in_progress: true,
            files: vec![
                BootstrapManifestFile {
                    destination: root.join("d3d9.dll").display().to_string(),
                    action: "overwritten".to_string(),
                    backup: Some(
                        "bootstrap-backups/m/1-d3d9.dll".to_string(),
                    ),
                    sha256: Some(sha256_file(&source.join("d3d9.dll")).expect("hash")),
                },
                BootstrapManifestFile {
                    destination: root.join("a.asi").display().to_string(),
                    action: "copied".to_string(),
                    backup: None,
                    sha256: Some(sha256_file(&source.join("a.asi")).expect("hash")),
                },
            ],
        };
        write_manifest(
            &state.join("bootstrap-installs").join("m.json"),
            manifest,
        )
        .expect("write manifest");
        let statuses = collect_bootstrap_installs(&root);
        assert!(statuses[0].in_progress);

        let uninstall = uninstall_bootstrap(&root, "m", DryRun::Apply).expect("recover");
        assert_eq!(uninstall.actions[0].action, "restored");
        assert_eq!(uninstall.actions[1].action, "unchanged");
        assert_eq!(
            fs::read(root.join("d3d9.dll")).expect("read restored"),
            b"original"
        );
        assert!(!root.join("a.asi").exists());
        assert!(!state.join("bootstrap-installs").join("m.json").exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_interrupted_install_refuses_a_file_changed_since_it_was_written()
    {
        let (root, source) = fixture("interrupted-changed");
        fs::write(source.join("a.asi"), b"new-a").expect("write fixture");
        fs::write(root.join("a.asi"), b"tampered").expect("write fixture");
        let state = state_directory(&root);
        let manifest = BootstrapManifest {
            version: 1,
            mod_id: "m".to_string(),
            installed_unix: unix_now(),
            in_progress: true,
            files: vec![BootstrapManifestFile {
                destination: root.join("a.asi").display().to_string(),
                action: "copied".to_string(),
                backup: None,
                sha256: Some(sha256_file(&source.join("a.asi")).expect("hash")),
            }],
        };
        write_manifest(
            &state.join("bootstrap-installs").join("m.json"),
            manifest,
        )
        .expect("write manifest");
        let error = uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("tampered file");
        assert!(error.to_string().contains("changed since the install"));
        assert_eq!(fs::read(root.join("a.asi")).expect("read"), b"tampered");
        assert!(state.join("bootstrap-installs").join("m.json").exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn an_interrupted_uninstall_is_finished_by_a_rerun()
    {
        let (root, source) = fixture("uninstall-resume");
        fs::write(source.join("a.asi"), b"new-a").expect("write fixture");
        fs::write(source.join("b.asi"), b"new-b").expect("write fixture");
        fs::write(root.join("a.asi"), b"old-a").expect("write fixture");
        fs::write(root.join("b.asi"), b"old-b").expect("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).expect("install");

        // A file that changed since the install stops the uninstall partway;
        // the record stays so the rest can be finished.
        fs::write(root.join("b.asi"), b"tampered").expect("write fixture");
        uninstall_bootstrap(&root, "m", DryRun::Apply).expect_err("tampered file refuses");
        let state = state_directory(&root);
        let manifest_path = state.join("bootstrap-installs").join("m.json");
        let manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&manifest_path).expect("read manifest"),
        )
        .expect("parse manifest");
        assert_eq!(manifest["in_progress"], serde_json::json!(true));

        // Resolve the tampered file and rerun: the already-restored file is
        // left alone and the remaining one is restored.
        fs::write(root.join("b.asi"), b"new-b").expect("write fixture");
        uninstall_bootstrap(&root, "m", DryRun::Apply).expect("finish uninstall");
        assert_eq!(fs::read(root.join("a.asi")).expect("read"), b"old-a");
        assert_eq!(fs::read(root.join("b.asi")).expect("read"), b"old-b");
        assert!(!manifest_path.exists());
        assert!(!state.join("bootstrap-backups").join("m").exists());
        remove_fixture_tree(&root);
    }

    #[test]
    fn status_reports_unchanged_changed_and_missing_files()
    {
        let (root, source) = fixture("status");
        fs::write(source.join("loader.asi"), b"loader").expect("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).expect("install");
        let statuses = collect_bootstrap_installs(&root);
        assert_eq!(statuses.len(), 1);
        assert!(!statuses[0].in_progress);
        assert_eq!(statuses[0].changed, 0);
        assert_eq!(statuses[0].missing, 0);

        fs::write(root.join("loader.asi"), b"tampered").expect("write fixture");
        let statuses = collect_bootstrap_installs(&root);
        assert_eq!(statuses[0].changed, 1);

        fs::remove_file(root.join("loader.asi")).expect("remove fixture");
        let statuses = collect_bootstrap_installs(&root);
        assert_eq!(statuses[0].missing, 1);
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_failed_install_restores_earlier_files_and_leaves_no_manifest()
    {
        let (root, source) = fixture("failure");
        fs::write(source.join("a.asi"), b"new-a").expect("write fixture");
        fs::write(source.join("b.asi"), b"new-b").expect("write fixture");
        fs::write(root.join("a.asi"), b"old-a").expect("write fixture");
        fs::write(root.join("b.asi"), b"old-b").expect("write fixture");
        let locked = root.join("b.asi");
        let mut permissions = fs::metadata(&locked)
            .expect("the test fixture is created before this assertion reads it")
            .permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&locked, permissions).expect("the test fixture is created before this assertion reads it");

        install_bootstrap(&root, "m", DryRun::Apply)
            .expect_err("writing over a read-only destination fails the install");

        assert_eq!(
            fs::read(root.join("a.asi")).expect("the test fixture is created before this assertion reads it"),
            b"old-a",
            "an earlier overwritten file is restored"
        );
        assert_eq!(
            fs::read(&locked).expect("the test fixture is created before this assertion reads it"),
            b"old-b",
            "the read-only original is untouched"
        );
        assert!(!state_directory(&root)
            .join("bootstrap-installs")
            .join("m.json")
            .exists());
        assert!(!state_directory(&root)
            .join("bootstrap-backups")
            .join("m")
            .exists());
        for entry in fs::read_dir(&root).expect("the test fixture is created before this assertion reads it").flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(
                !name.contains(".sa-tmp") && !name.contains(".staging-"),
                "staging file left behind: {name}"
            );
        }
        remove_fixture_tree(&root);
    }

    #[test]
    fn a_second_provider_must_wait_for_the_recorded_owner_to_be_uninstalled()
    {
        let (root, source) = fixture("ownership");
        fs::write(source.join("loader.asi"), b"first").expect("write fixture");
        install_bootstrap(&root, "m", DryRun::Apply).expect("install first provider");

        let source_two = root.join("source2");
        fs::create_dir_all(&source_two).expect("create fixture");
        fs::write(source_two.join("loader.asi"), b"second").expect("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m2")).expect("create fixture");
        let config = serde_json::json!({
            "version": 1,
            "id": "m2",
            "package": "x",
            "source_root": source_two.display().to_string(),
            "enabled": true,
            "install_roots": [{
                "source": ".",
                "target": ".",
                "kind": "bootstrap",
                "enabled": true,
                "optional": false
            }]
        });
        fs::write(state.join("mods").join("m2").join("mod.json"), config.to_string())
            .expect("write fixture");

        let error = install_bootstrap(&root, "m2", DryRun::Apply)
            .expect_err("the recorded owner must be uninstalled first");
        assert!(
            error.to_string().contains("owned by bootstrap install `m`"),
            "{error}"
        );
        assert_eq!(fs::read(root.join("loader.asi")).expect("read"), b"first");

        uninstall_bootstrap(&root, "m", DryRun::Apply).expect("uninstall first provider");
        install_bootstrap(&root, "m2", DryRun::Apply).expect("install second provider");
        assert_eq!(fs::read(root.join("loader.asi")).expect("read"), b"second");
        uninstall_bootstrap(&root, "m2", DryRun::Apply).expect("uninstall second provider");
        remove_fixture_tree(&root);
    }
}
