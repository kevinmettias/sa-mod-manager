//! The bootstrap-install command: plan the files, record them, back up originals and copy each file into the game root.

use crate::prelude::BTreeMap;
use crate::prelude::unix_now;
use crate::prelude::AppError;
use crate::prelude::DryRun;
use crate::prelude::Path;
use crate::prelude::PathBuf;
use crate::prelude::acquire_run_lock;
use crate::prelude::copy_file_atomic;
use crate::prelude::destination_is_identical;
use crate::prelude::fs;
use crate::prelude::safe_name;
use crate::prelude::sha256_file;
use crate::prelude::state_directory;
use super::completion::{earlier_install, forget_attempt, left_to_install, with_earlier_files};
use super::{BootstrapInstallReport, recorded_destination_owners, normalized_path, display_destination, write_manifest, BootstrapManifest, UndoAction, BootstrapInstallAction, BootstrapManifestFile, state_relative, undo_actions};

/// Let package-declared executable plugins validate a bootstrap install before
/// any manifest, backup or game-folder file is written.
fn validate_bootstrap_install(
    game_root: &Path,
    mod_id: &str,
    files: &[(String, String)],
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_bootstrap_install_with_plugins(&spec.plugins, game_root, mod_id, files);
}

pub(super) fn validate_bootstrap_install_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    mod_id: &str,
    files: &[(String, String)],
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateBootstrapInstall))
    {
        return Ok(());
    }
    let planned: Vec<serde_json::Value> = files
        .iter()
        .map(|(source, destination)| {
            serde_json::json!({
                "source": source,
                "destination": destination,
            })
        })
        .collect();
    let payload = serde_json::json!({
        "mod_id": mod_id,
        "files": planned,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateBootstrapInstall)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateBootstrapInstall.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid bootstrap install verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the bootstrap install: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

/// Install one mod's bootstrap roots as a persistent, reversible runtime layer,
/// or put in what an earlier install of it lacks.
/// The command owns only what it writes: existing destinations are backed up,
/// the game executable is never touched, and uninstall restores or removes the
/// exact files it recorded.
pub fn install_bootstrap(
    game_root: &Path,
    mod_id: &str,
    dry_run: DryRun,
) -> Result<BootstrapInstallReport, AppError>
{
    use crate::prelude::read_mod_config_json;
    let dry_run = dry_run.is_check();
    let id = safe_name(mod_id);
    let _run_lock = acquire_run_lock(game_root)?;
    let state = state_directory(game_root);
    let manifest_path = state.join("bootstrap-installs").join(format!("{id}.json"));
    let earlier = earlier_install(game_root, &manifest_path, &id)?;
    let config_path = state.join("mods").join(&id).join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let mut skipped = Vec::new();
    let mut planned = Vec::new();
    for file in super::super::bootstrap_plan::plan_bootstrap_files(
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
    let planned = left_to_install(earlier.as_ref(), planned);
    if planned.is_empty()
    {
        return Err(AppError::Usage(format!(
            "every loader file of `{id}` is in the game folder already; `bootstrap-uninstall {id}` takes them out"
        )));
    }
    let owners = recorded_destination_owners(&state);
    for file in &planned
    {
        if let Some(owner) = owners.get(&normalized_path(&file.destination)).filter(|owner| return **owner != id)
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
    // The backups of an earlier install keep their numbers.
    let first_number = earlier.as_ref().map_or(0, |earlier| return earlier.files.len());
    let planned_backups = planned_backup_paths(&state, &id, first_number, &planned);
    if !dry_run
    {
        let planned_files: Vec<(String, String)> = planned
            .iter()
            .map(|file| {
                (
                    file.source.display().to_string(),
                    file.destination.display().to_string(),
                )
            })
            .collect();
        validate_bootstrap_install(game_root, &id, &planned_files)?;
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
                files: with_earlier_files(earlier.as_ref(), planned_manifest_files(game_root, &planned, &planned_backups)?),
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
                    forget_attempt(&manifest_path, earlier, &planned_backups);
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
            files: with_earlier_files(earlier.as_ref(), manifest_files),
        },
    )?;
    return Ok(report);
}

/// The backup path each planned file would use, or `None` when the
/// destination does not exist yet. Shared by the in-progress manifest and the
/// install loop so both name the same file.
pub(super) fn planned_backup_paths(
    state: &Path,
    id: &str,
    first_number: usize,
    planned: &[super::super::bootstrap_plan::PlannedBootstrapFile],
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
                    .join(format!("{}-{}", first_number.saturating_add(index), file_name(&file.destination))),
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
pub(super) fn planned_manifest_files(
    game_root: &Path,
    planned: &[super::super::bootstrap_plan::PlannedBootstrapFile],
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

pub(super) fn apply_one_file(
    game_root: &Path,
    file: &super::super::bootstrap_plan::PlannedBootstrapFile,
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

/// Whether a file carries the read-only attribute.
pub(super) fn is_read_only(path: &Path) -> bool
{
    return fs::metadata(path).is_ok_and(|metadata| metadata.permissions().readonly());
}

pub(super) fn file_name(path: &Path) -> String
{
    return path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
}
