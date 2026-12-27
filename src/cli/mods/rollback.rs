//! `mod rollback`: restore a captured version of a mod and redeploy the environment.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, list_mod_versions, acquire_run_lock, restore_mod_version, print_json_report, Path, read_active_profile, state_directory, read_profile_json, environment_status, rebuild_environment};

pub(in crate::cli) fn handle_mod_rollback_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut to: Option<String> = None;
    let mut yes = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--to" => to = iter.next(),
            "--yes" => yes = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod rollback takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod rollback needs a mod id"))?;
    if !yes
    {
        return Err(usage_error(
            "mod rollback changes the imported version; re-run with --yes (or use `mod versions` to inspect)",
        ));
    }
    let key = match to
    {
        Some(key) => key,
        None => {
            let entries = list_mod_versions(&game_root, &id)?;
            entries
                .last()
                .map(|entry| entry.key.clone())
                .ok_or_else(|| usage_error("this mod has no captured versions to roll back to"))?
        }
    };
    let report = {
        let _lock = acquire_run_lock(&game_root)?;
        restore_mod_version(&game_root, &id, &key)?
    };
    // Rebuilding takes the run lock itself; holding the restore's lock made
    // every rebuild refuse as "another run is already in progress".
    redeploy_cow_after_rollback(&game_root, &id);
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("rolled back {} to {}", report.mod_id, report.restored_key);
    if let Some(captured) = &report.captured_current
    {
        println!("captured the previous current version as {captured}");
    }
    println!("redeploy or rebuild the profile environment to use the restored version");
    return Ok(());
}

/// After a library rollback, rebuild the active profile's COW environment so the
/// next launch uses the restored version. Native profiles have no environment.
/// The active profile is the one every other command uses: the selected one,
/// or the default when none was ever selected.
pub(in crate::cli) fn redeploy_cow_after_rollback(game_root: &Path, mod_id: &str)
{
    let active = read_active_profile(game_root);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{active}.json"));
    let Ok(profile) = read_profile_json(&profile_path) else {
        return;
    };
    if !profile.mods.iter().any(|entry| entry.id == mod_id)
    {
        return;
    }
    let Ok(status) = environment_status(game_root, &active) else {
        return;
    };
    if !status.built
    {
        return;
    }
    match rebuild_environment(game_root, &active)
    {
        Ok(report) => println!(
            "rebuilt environment: {} ({} overlay files)",
            report.environment_root, report.stats.overlay_files
        ),
        Err(err) => println!("warning: environment not rebuilt: {err}"),
    }
}
