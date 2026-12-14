//! Rebuilding an environment with the old one kept in the trash and the player's data carried across.

use super::{log_warn, log_info, Path, CowBuildReport, AppError, CowBuildOptions, CowBuildProgress, acquire_run_lock, ensure_environment_preflight, has_environment_hold, deployment_directory, build_environment_with_options_and_progress_locked, human_bytes, PathBuf, fs, environment_root, discover_install_at, state_directory, safe_name, unix_now, collect_files_recursive, ErrorContext};

/// Rebuild an environment, keeping the previous one in the manager trash so it
/// remains restorable. Used after a mod rollback or a profile change.
pub(crate) fn rebuild_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowBuildReport, AppError>
{
    return rebuild_environment_with_options(
        game_root,
        profile_name,
        CowBuildOptions::default(),
    );
}

pub(crate) fn rebuild_environment_with_options(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
) -> Result<CowBuildReport, AppError>
{
    return rebuild_environment_with_options_and_progress(
        game_root,
        profile_name,
        options,
        None,
    );
}

pub(crate) fn rebuild_environment_with_options_and_progress(
    game_root: &Path,
    profile_name: &str,
    options: CowBuildOptions,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(CowBuildProgress)>,
) -> Result<CowBuildReport, AppError>
{
    let _lock = acquire_run_lock(game_root)?;
    // Refused before the current environment goes to the trash, so it stays.
    super::super::baseline::ensure_no_mods_in_place(game_root, "rebuilding an environment")?;
    ensure_environment_preflight(game_root, profile_name, options.force)?;
    // The player's data the game wrote into the environment (CLEO's script
    // saves) is not the build's to discard: it moves into the new one.
    let carried = stash_environment_user_data(game_root, profile_name)?;
    // Only a built environment goes to trash; a failed build's leftover
    // folder is reused by the build below.
    if has_environment_hold(game_root, profile_name)
    {
        let deployments = deployment_directory(game_root, profile_name);
        super::super::trash::move_paths_to_trash(game_root, "cow", &[deployments])?;
    }
    let report = build_environment_with_options_and_progress_locked(
        game_root,
        profile_name,
        options,
        progress,
    )?;
    if let Err(err) = restore_environment_user_data(game_root, profile_name, &carried)
    {
        log_warn!(
            "the rebuilt environment of `{profile_name}` lacks some of the player's data the old one held ({err}); it is in the trash with the previous environment"
        );
    }
    // The new environment verified before `build_...` returned. Only now is it
    // safe to discard older environments beyond the configured keep count; a
    // failed build above left the previous environment in trash restorable.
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
    return Ok(report);
}

/// The player's data a rebuild carries from the old environment into the new
/// one: copied aside before the old environment goes to the trash, put into
/// the new one once it is built. The copy is removed however the rebuild ends;
/// the old environment, data included, stays restorable from the trash.
pub(super) struct CarriedUserData
{
    pub(super) stash: Option<PathBuf>,
}

impl Drop for CarriedUserData
{
    fn drop(&mut self)
    {
        if let Some(stash) = &self.stash
        {
            let _ = fs::remove_dir_all(stash);
        }
    }
}

/// Copy aside the player's data the game wrote into the environment: the
/// adapter's game-tree user-data folders (San Andreas: CLEO's script saves).
pub(super) fn stash_environment_user_data(game_root: &Path, profile_name: &str) -> Result<CarriedUserData, AppError>
{
    let mut carried = CarriedUserData { stash: None };
    let root = environment_root(game_root, profile_name);
    let folders = discover_install_at(game_root).map_or(&[][..], |install| install.adapter.game_tree_user_data_folders());
    let stash = state_directory(game_root).join("tmp").join(format!(
        "environment-user-data-{}-{}-{}",
        safe_name(profile_name),
        std::process::id(),
        unix_now()
    ));
    for folder in folders.iter().filter(|folder| root.join(folder).is_dir())
    {
        carried.stash = Some(stash.clone());
        for file in collect_files_recursive(&root.join(folder))?
        {
            let Ok(relative) = file.strip_prefix(&root) else {
                continue;
            };
            let copy = stash.join(relative);
            if let Some(parent) = copy.parent()
            {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&file, &copy).with_context(|| format!("keep {}", file.display()))?;
        }
    }
    return Ok(carried);
}

/// Put the carried data into the rebuilt environment. A file the new build
/// placed itself (a mod shipping that path) keeps the build's bytes.
pub(super) fn restore_environment_user_data(game_root: &Path, profile_name: &str, carried: &CarriedUserData) -> Result<(), AppError>
{
    let Some(stash) = &carried.stash else {
        return Ok(());
    };
    let root = environment_root(game_root, profile_name);
    for file in collect_files_recursive(stash)?
    {
        let Ok(relative) = file.strip_prefix(stash) else {
            continue;
        };
        let destination = root.join(relative);
        if destination.exists()
        {
            continue;
        }
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&file, &destination).with_context(|| format!("carry {}", destination.display()))?;
    }
    return Ok(());
}
