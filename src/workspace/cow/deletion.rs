//! Removing an environment into the manager trash.

use super::{log_info, log_warn, Path, AppError, acquire_run_lock, deployment_directory, has_environment_hold, human_bytes};

/// Let package-declared executable plugins validate moving an environment to
/// trash before any deployment directory is changed.
fn validate_environment_delete(
    game_root: &Path,
    profile_name: &str,
    deployments: &Path,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_environment_delete_with_plugins(
        &spec.plugins,
        game_root,
        profile_name,
        deployments,
    );
}

pub(super) fn validate_environment_delete_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    profile_name: &str,
    deployments: &Path,
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateEnvironmentDelete))
    {
        return Ok(());
    }
    let payload = serde_json::json!({
        "profile": profile_name,
        "environment_root": deployments.display().to_string(),
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateEnvironmentDelete)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateEnvironmentDelete.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid environment delete verdict",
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
                "plugin `{}` rejected the environment delete: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

/// Remove an environment into the manager trash. Returns whether one existed.
pub(crate) fn delete_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<bool, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    let deployments = deployment_directory(game_root, profile_name);
    // A folder without a built environment is a failed build's debris, not an
    // environment batch to keep; trashing it would evict a real one.
    if !has_environment_hold(game_root, profile_name)
    {
        return Ok(false);
    }
    validate_environment_delete(game_root, profile_name, &deployments)?;
    super::super::trash::move_paths_to_trash(game_root, "cow", &[deployments])?;
    match super::super::trash::prune_trash_kind(
        game_root,
        "cow",
        crate::settings::environment_trash_keep(),
    )
    {
        Ok((removed, bytes)) if removed > 0 =>
        {
            log_info!(
                "pruned {removed} old environment batch(es) from trash, {} freed",
                human_bytes(bytes)
            );
        }
        Ok(_) => {}
        Err(err) => log_warn!("could not prune old environment trash: {err}"),
    }
    return Ok(true);
}
