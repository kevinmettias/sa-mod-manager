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

    fn is_in_progress(self) -> bool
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
    /// The original was read-only; uninstall gives the attribute back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    read_only: bool,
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
    // A loader proxy finds only the game root, so two files of one name
    // (`x64/dinput8.dll` and `x86/dinput8.dll`) land on one game file. The
    // second would overwrite the first while the record describes the
    // first, and the install could never be undone: refuse before writing.
    let mut destinations: BTreeMap<String, &Path> = BTreeMap::new();
    for file in &planned
    {
        if let Some(first) = destinations.insert(normalized_path(&file.destination), &file.source)
        {
            return Err(AppError::Usage(format!(
                "{} and {} would both install to {}; keep one of them out of `{id}`'s bootstrap roots",
                first.display(),
                file.source.display(),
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
                read_only: false,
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
        let read_only = exists && is_read_only(&file.destination);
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
                read_only,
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
            read_only,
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
            read_only: exists && !identical && is_read_only(&file.destination),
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
    // The record stores absolute paths and lives in the game folder's own
    // state, so a copied or moved game folder carries the original's record.
    // Acting on it would restore or remove another folder's files: every file
    // it names must be in this game root, or the record is left as it is.
    for file in &manifest.files
    {
        if crate::prelude::ensure_destination_allowed(game_root, Path::new(&file.destination)).is_err()
        {
            return Err(AppError::Usage(format!(
                "bootstrap install `{id}` records {} outside {}; it belongs to another game folder (copied or moved?) and is left as it is",
                file.destination,
                game_root.display()
            )));
        }
    }
    // The record's own state decides how its files are judged, so it is read
    // before this uninstall marks it: a completed install is checked strictly,
    // an interrupted one is recovered.
    let install_state = BootstrapState::from_in_progress(manifest.in_progress);
    if install_state != BootstrapState::Installing
    {
        // Every file is checked before any changes, so an uninstall refuses
        // exactly what its dry run refuses and never stops half way.
        for file in manifest.files.iter().filter(|file| file.action != "unchanged")
        {
            ensure_unchanged_since_install(file, &PathBuf::from(&file.destination))?;
        }
    }
    if !dry_run
    {
        // An uninstall is a mutation like the install: mark the record as a
        // bootstrap operation in progress first, so a crash leaves the same
        // recoverable state and a rerun finishes the remaining files.
        manifest.in_progress = BootstrapState::Installing.is_in_progress();
        write_manifest(&manifest_path, manifest.clone())?;
    }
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
            Some(relative_backup) => restore_backup(file, &destination, &state.join(relative_backup))?,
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
