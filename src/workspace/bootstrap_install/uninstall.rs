//! The bootstrap-uninstall command: restore backed-up originals, remove installed files, and recover an interrupted run.

use crate::prelude::AppError;
use crate::prelude::DryRun;
use crate::prelude::Path;
use crate::prelude::PathBuf;
use crate::prelude::acquire_run_lock;
use crate::prelude::copy_file_atomic;
use crate::prelude::fs;
use crate::prelude::safe_name;
use crate::prelude::sha256_file;
use crate::prelude::state_directory;
use super::{BootstrapInstallReport, BootstrapManifest, BootstrapState, write_manifest, BootstrapInstallAction, display_destination, BootstrapManifestFile};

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
    let journal = super::super::transaction::Journal::new(manifest_path.clone());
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
        validate_bootstrap_uninstall(game_root, &manifest)?;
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

/// Let package-declared executable plugins validate a bootstrap uninstall
/// before any game-folder file or backup is changed.
fn validate_bootstrap_uninstall(
    game_root: &Path,
    manifest: &BootstrapManifest,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_bootstrap_uninstall_with_plugins(&spec.plugins, game_root, manifest);
}

pub(super) fn validate_bootstrap_uninstall_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    manifest: &BootstrapManifest,
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateBootstrapUninstall))
    {
        return Ok(());
    }
    let manifest_value = serde_json::to_value(manifest)
        .map_err(|err| AppError::Tool(format!("serialize bootstrap manifest: {err}")))?;
    let payload = serde_json::json!({ "manifest": manifest_value });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateBootstrapUninstall)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateBootstrapUninstall.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid bootstrap uninstall verdict",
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
                "plugin `{}` rejected the bootstrap uninstall: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

/// Undo one row of an interrupted install. A file still holding the bytes the
/// install would have written is restored or removed; one the crash never
/// reached is left alone. Anything else refuses rather than guessing, exactly
/// like the completed-manifest path.
pub(super) fn recover_interrupted_file(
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

pub(super) fn restore_backup(file: &BootstrapManifestFile, destination: &Path, backup: &Path) -> Result<(), AppError>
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

pub(super) fn remove_installed(destination: &Path) -> Result<(), AppError>
{
    // A file marked read-only since the install is still the install's.
    sa_mod_manager_file_system::clear_read_only(destination)?;
    fs::remove_file(destination)?;
    return Ok(());
}

pub(super) fn ensure_unchanged_since_install(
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
