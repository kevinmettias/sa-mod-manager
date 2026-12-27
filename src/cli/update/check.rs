//! `update check` and `update status`: query the providers, and read the last check's cache.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, read_update_cache, UpdateCheckItem, print_json_report, check_updates_matching};

/// `update status` reads the last check's cache; it never queries a provider.
pub(in crate::cli) fn handle_update_status_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let cache = read_update_cache(&game_root);
    if json
    {
        let items: Vec<&UpdateCheckItem> = cache.values().collect();
        print_json_report(&items)?;
        return Ok(());
    }
    println!("cached: {} mod(s)", cache.len());
    for item in cache.values()
    {
        println!(
            "{:<40} {:>10} -> {:<10} {}",
            item.mod_id,
            item.current_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.latest_version,
            item.status
        );
    }
    return Ok(());
}

pub(in crate::cli) fn handle_update_check_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut only: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--mod" => only = Some(iter.next().ok_or_else(|| usage_error("--mod needs a mod id"))?),
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let report = check_updates_matching(&game_root, only.as_deref())?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize update report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("checked: {} mod(s)", report.items.len());
    for item in &report.items
    {
        println!(
            "{:<40} {:>10} -> {:<10} {}",
            item.mod_id,
            item.current_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.latest_version,
            item.status
        );
    }
    for skipped in &report.skipped
    {
        println!("skipped: {skipped}");
    }
    for error in &report.errors
    {
        println!("error: {error}");
    }
    return Ok(());
}
