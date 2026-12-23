//! Rolls an update batch back to the versions and profile snapshot it captured.

use super::super::update_history::restore_mod_version;
use super::{Serialize, UpdateBatch, Path, AppError, acquire_run_lock, RunLock, read_batch, BatchState, write_batch, state_directory, safe_name, redeploy_after_batch};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct UpdateRollbackReport
{
    pub(crate) batch: UpdateBatch,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) environment_rebuilt: Option<String>,
}

/// Whether a rollback also rebuilds the active profile's environment.
#[derive(Clone, Copy)]
pub(crate) enum Redeployment
{
    Redeploy,
    Skip,
}

impl Redeployment
{
    pub(super) fn is_redeploying(self) -> bool
    {
        return matches!(self, Redeployment::Redeploy);
    }
}

/// Let package-declared executable plugins validate an update batch rollback
/// before any mod version or profile snapshot is restored.
fn validate_update_rollback(
    game_root: &Path,
    batch_id: &str,
    redeploy: bool,
    batch_status: &str,
    mod_ids: &[String],
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_update_rollback_with_plugins(
        &spec.plugins,
        game_root,
        batch_id,
        redeploy,
        batch_status,
        mod_ids,
    );
}

pub(super) fn validate_update_rollback_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    batch_id: &str,
    redeploy: bool,
    batch_status: &str,
    mod_ids: &[String],
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateUpdateRollback))
    {
        return Ok(());
    }
    let payload = serde_json::json!({
        "batch_id": batch_id,
        "redeploy": redeploy,
        "status": batch_status,
        "mods": mod_ids,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateUpdateRollback)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateUpdateRollback.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid update rollback verdict",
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
                "plugin `{}` rejected the update rollback: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

pub(crate) fn rollback_update_batch(
    game_root: &Path,
    batch_id: &str,
    redeploy: Redeployment,
) -> Result<UpdateRollbackReport, AppError>
{
    // Restoring library sources and the profile writes the same files an
    // import or deployment reads; serialize with them for the whole rollback.
    let run_lock = acquire_run_lock(game_root)?;
    return rollback_update_batch_locked(game_root, batch_id, redeploy, run_lock);
}

/// The rollback body, run while `run_lock` is held; the lock is moved into the
/// redeploy step so it is released exactly when the rebuild starts.
pub(super) fn rollback_update_batch_locked(
    game_root: &Path,
    batch_id: &str,
    redeploy: Redeployment,
    run_lock: RunLock,
) -> Result<UpdateRollbackReport, AppError>
{
    let redeploy = redeploy.is_redeploying();
    let mut batch = read_batch(game_root, batch_id)?;
    if BatchState::parse(&batch.status) == Some(BatchState::RolledBack)
    {
        return Ok(UpdateRollbackReport {
            batch,
            environment_rebuilt: None,
        });
    }
    let mod_ids: Vec<String> = batch
        .items
        .iter()
        .map(|item| item.mod_id.clone())
        .collect();
    validate_update_rollback(
        game_root,
        batch_id,
        redeploy,
        &batch.status,
        &mod_ids,
    )?;
    // Mark the rollback itself durable before the first restore. An interruption
    // then leaves `rollback-running` plus the per-item progress written below,
    // and a re-run continues with the items still marked `applied`.
    batch.transition(BatchState::RollbackRunning)?;
    write_batch(game_root, &batch)?;
    let mut restored = std::collections::BTreeSet::new();
    let mut incomplete = false;
    for index in (0..batch.items.len()).rev()
    {
        let Some(item) = batch.items.get(index) else
        {
            continue;
        };
        // Every status that may have changed the library source is rolled back,
        // including a failed version write, an import interrupted while
        // `applying`, and a previous rollback that failed (retried).
        // An item proven never to reach its import changed nothing, whatever
        // its status says.
        let mutated = matches!(
            item.status.as_str(),
            "applying"
                | "applied"
                | "applied-version-write-failed"
                | "failed"
                | "rollback-failed"
                | "rollback-unavailable"
        ) && item.reached_import != Some(false);
        if !mutated
        {
            continue;
        }
        let mod_id = item.mod_id.clone();
        let Some(key) = item.captured_key.clone() else {
            mark_rollback_item(
                &mut batch,
                index,
                "rollback-unavailable",
                Some("no pre-mutation version was recorded; this item cannot be restored".to_string()),
            );
            incomplete = true;
            write_batch(game_root, &batch)?;
            continue;
        };
        match restore_mod_version(game_root, &mod_id, &key)
        {
            Ok(_) => {
                mark_rollback_item(&mut batch, index, "rolled-back", None);
                restored.insert(mod_id);
            }
            Err(err) => {
                mark_rollback_item(&mut batch, index, "rollback-failed", Some(format!("{err}")));
                incomplete = true;
            }
        }
        write_batch(game_root, &batch)?;
    }
    // The per-mod versions restore sources/configs; the profile bundle restores
    // membership, order, options and any hand edits the batch may have changed.
    if let Some(recorded) = batch.snapshot.clone()
    {
        // Recorded by absolute path: once the game folder moved, the snapshot
        // is at the same place in the state folder it moved along with.
        let snapshot = crate::reporting::rehome_state_path(Path::new(&recorded), &state_directory(game_root));
        if snapshot.is_file()
        {
            // A mod whose restore failed (or had nothing to restore) still runs
            // its new files; its config must keep describing them, so the
            // snapshot restores the profile but not that mod's config.
            let unrestored: std::collections::BTreeSet<String> = batch
                .items
                .iter()
                .filter(|item| matches!(item.status.as_str(), "rollback-failed" | "rollback-unavailable"))
                .map(|item| safe_name(&item.mod_id))
                .collect();
            match super::super::profile_bundle::import_profile_bundle_keeping(
                game_root,
                super::super::profile_bundle::ProfileBundleRequest {
                    bundle_path: &snapshot,
                    name_override: Some(&batch.profile),
                    force: true,
                    activate: false,
                },
                &unrestored,
            )
            {
                Ok(imported) => batch.notes.push(format!(
                    "restored the pre-update profile snapshot ({} mod(s))",
                    imported.imported_mods
                )),
                Err(err) =>
                {
                    incomplete = true;
                    batch
                        .notes
                        .push(format!("could not restore the profile snapshot: {err}"));
                }
            }
        }
        else
        {
            incomplete = true;
            batch
                .notes
                .push(format!("profile snapshot {} is missing", snapshot.display()));
        }
    }
    let final_state = if incomplete
    {
        BatchState::RollbackIncomplete
    }
    else
    {
        BatchState::RolledBack
    };
    batch.transition(final_state)?;
    let environment_rebuilt = if redeploy
    {
        redeploy_after_batch(game_root, run_lock, &mut batch, &restored)?
    }
    else
    {
        write_batch(game_root, &batch)?;
        None
    };
    return Ok(UpdateRollbackReport {
        batch,
        environment_rebuilt,
    });
}

/// Record a rollback outcome on the batch item at `index`.
fn mark_rollback_item(batch: &mut UpdateBatch, index: usize, status: &str, error: Option<String>)
{
    let Some(item) = batch.items.get_mut(index) else
    {
        return;
    };
    item.status = status.to_string();
    item.error = error;
}
