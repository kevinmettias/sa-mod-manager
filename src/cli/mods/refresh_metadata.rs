//! `mod refresh-metadata`: re-read mods' package and readme metadata.

use super::{AppError, default_game_root_path, GAME_FLAG, PathBuf, usage_error, GAME_FLAG_REQUIRES_PATH, refresh_display_metadata, DisplayRefreshOptions, print_json_report};

pub(in crate::cli) fn handle_mod_refresh_metadata_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut ids: Vec<String> = Vec::new();
    let mut all = false;
    let mut no_network = false;
    let mut force = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
            "--no-network" => no_network = true,
            "--force" => force = true,
            "--json" => json = true,
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => ids.push(other.to_string()),
        }
    }
    if !all && ids.is_empty()
    {
        return Err(usage_error(
            "mod refresh-metadata needs a mod id or --all",
        ));
    }
    let report = refresh_display_metadata(
        &game_root,
        if all
        {
            None
        }
        else
        {
            Some(&ids)
        },
        DisplayRefreshOptions {
            network: !no_network,
            require_confirmed: false,
            force,
        },
    )?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!(
            "metadata: {} refreshed, {} skipped, {} error(s)",
            report.refreshed.len(),
            report.skipped.len(),
            report.errors.len()
        );
        for error in report.errors
        {
            println!("  error: {error}");
        }
    }
    return Ok(());
}
