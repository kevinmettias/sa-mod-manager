//! Restoring a snapshot, and returning to the pre-restore snapshot when that fails.

use std::sync::atomic::{AtomicBool, Ordering};
use super::{log_warn, Path, AppError, state_directory, fs, StateBackupTarget, StateBackupFile, PathBuf, global_paths, is_steam_account_record_name, global_state_base, StateBackupRestoreReport, snapshot_directory, read_manifest, verify_state_backup, acquire_run_lock, create_state_backup_inner, Pruning, sha256_file, StateBackupManifest, is_blocked_directory, is_blocked_file, BTreeSet, plan_files, PlannedFile, scope_root, object_store, copy_file_atomic};

mod preconditions;
mod destination;

pub(super) use self::preconditions::ensure_restore_allowed;
pub(super) use self::destination::destination_for;
pub(super) use self::destination::game_snapshot_destination;

// scope: allow: this value is the process's own registry, written only by its owning module
pub(super) static RESTORING: AtomicBool = AtomicBool::new(false);

pub(crate) fn restore_state_backup(
    target: StateBackupTarget<'_>,
    id: &str,
) -> Result<StateBackupRestoreReport, AppError>
{
    let snapshot_directory_value = snapshot_directory(target, id);
    let manifest = read_manifest(&snapshot_directory_value)?;
    if manifest.in_progress
    {
        return Err(AppError::Usage(format!(
            "state backup {id} was interrupted and cannot be restored"
        )));
    }
    let verify = verify_state_backup(target, id)?;
    if !verify.ok
    {
        return Err(AppError::Usage(format!(
            "state backup {id} is damaged ({} missing, {} corrupt); restore refused",
            verify.missing.len(),
            verify.corrupt.len()
        )));
    }
    let _restore_guard = RestoreGuard::new();
    let _lock = match target
    {
        StateBackupTarget::Game(game_root) =>
        {
            ensure_restore_allowed(game_root)?;
            Some(acquire_run_lock(game_root)?)
        }
        StateBackupTarget::Global => None,
    };
    if let StateBackupTarget::Game(game_root) = target
    {
        validate_state_restore(game_root, id, manifest.files.len())?;
    }
    // Do not prune here: the snapshot being restored may be older than the
    // retention window, and its objects must survive until the restore ends.
    let pre = create_state_backup_inner(
        target,
        &format!("before restore {id}"),
        "pre-restore",
        Pruning::Keep,
    )?;
    // Applying the snapshot, removing what it does not hold and checking
    // every file is one step: whichever part fails, the state goes back to
    // the pre-restore snapshot as a whole.
    let outcome = (|| -> Result<(usize, usize), AppError> {
        let restored = apply_manifest(target, &manifest)?;
        let removed = remove_extras(target, &manifest, &pre.id)?;
        for file in manifest.files.iter().filter(|file| is_restorable(target, file))
        {
            let destination = destination_for(target, file)?;
            let actual = sha256_file(&destination)?;
            if actual != file.sha256
            {
                return Err(AppError::Tool(format!(
                    "restored file {} does not match its recorded hash",
                    destination.display()
                )));
            }
        }
        return Ok((restored, removed));
    })();
    let (restored, removed) = match outcome
    {
        Ok(counts) => counts,
        Err(err) =>
        {
            return_to_snapshot(target, &pre.id);
            return Err(err.context(format!(
                "restore state backup {id}; the state was returned to the pre-restore snapshot {}",
                pre.id
            )));
        }
    };
    return Ok(StateBackupRestoreReport {
        id: id.to_string(),
        restored,
        removed,
        pre_restore: pre.id,
    });
}

/// Let package-declared executable plugins validate restoring a game state
/// snapshot before any state file is replaced or removed.
fn validate_state_restore(
    game_root: &Path,
    id: &str,
    file_count: usize,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_state_restore_with_plugins(&spec.plugins, game_root, id, file_count);
}

pub(super) fn validate_state_restore_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    id: &str,
    file_count: usize,
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateStateRestore))
    {
        return Ok(());
    }
    let payload = serde_json::json!({
        "id": id,
        "files": file_count,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateStateRestore)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateStateRestore.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid state restore verdict",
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
                "plugin `{}` rejected the state restore: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

pub(super) fn apply_manifest(
    target: StateBackupTarget<'_>,
    manifest: &StateBackupManifest,
) -> Result<usize, AppError>
{
    let mut restored = 0usize;
    for file in manifest.files.iter().filter(|file| is_restorable(target, file))
    {
        apply_file(target, file)?;
        restored = restored.saturating_add(1);
    }
    return Ok(restored);
}

/// Whether a snapshot's file is put back by a restore. A snapshot taken before
/// a path was excluded from backups can still hold it; such a file describes
/// the game folder or a live process, not a setting, and is left as it is.
pub(super) fn is_restorable(target: StateBackupTarget<'_>, file: &StateBackupFile) -> bool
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
pub(super) fn return_to_snapshot(target: StateBackupTarget<'_>, id: &str)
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

pub(super) fn remove_extras(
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
            super::super::trash::move_paths_to_trash(game_root, "state-restore", &paths)?;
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

pub(super) fn apply_file(target: StateBackupTarget<'_>, file: &StateBackupFile) -> Result<(), AppError>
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

pub(super) struct RestoreGuard;

impl RestoreGuard
{
    pub(super) fn new() -> Self
    {
        // atomic-ordering: allow: the flag only suppresses an advisory automatic snapshot; a stale read costs one skipped snapshot, never data
        RESTORING.store(true, Ordering::Relaxed);
        return Self;
    }
}

impl Drop for RestoreGuard
{
    fn drop(&mut self)
    {
        // atomic-ordering: allow: the flag only suppresses an advisory automatic snapshot; a stale read costs one skipped snapshot, never data
        RESTORING.store(false, Ordering::Relaxed);
    }
}
