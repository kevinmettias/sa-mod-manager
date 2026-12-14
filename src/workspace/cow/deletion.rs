//! Removing an environment into the manager trash.

use super::{log_info, log_warn, Path, AppError, acquire_run_lock, deployment_directory, has_environment_hold, human_bytes};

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
