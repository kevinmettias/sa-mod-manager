//! `crash-dumps` and `crash-report`: whether Windows saves a game's whole memory when it crashes, and the report of a game's latest crash.

use crate::prelude::{AppError, PathBuf, unix_now};
use super::{GAME_FLAG, GAME_FLAG_REQUIRES_PATH, default_game_root_path, print_json_report, usage_error};

/// How far back `crash-report` looks without `--within`.
const DEFAULT_WITHIN_MINUTES: u64 = 60;

/// `crash-dumps [status|enable|disable] [--json] [--game]`.
pub(super) fn handle_crash_dumps_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action = "status".to_string();
    let mut json = false;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "status" | "enable" | "disable" => action = argument,
            "--json" => json = true,
            GAME_FLAG =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => return Err(AppError::CommandLine(format!("unexpected argument `{other}`"))),
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let settings = match action.as_str()
    {
        "enable" => crate::game_launch::enable_crash_dumps(&game_root)?,
        "disable" => crate::game_launch::disable_crash_dumps(&game_root)?,
        _ => crate::game_launch::crash_dump_settings(&game_root),
    };
    if json
    {
        let value = serde_json::json!({
            "folder": crate::game_launch::crash_dump_folder().display().to_string(),
            "programs": settings,
        });
        return print_json_report(&value);
    }
    if settings.is_empty()
    {
        println!("no game package names the programs of {}", game_root.display());
        return Ok(());
    }
    println!("crash dump folder: {}", crate::game_launch::crash_dump_folder().display());
    for setting in &settings
    {
        let state = if setting.is_ready()
        {
            "a full memory dump is saved in the folder above".to_string()
        }
        else
        {
            match &setting.folder
            {
                Some(folder) => format!("Windows saves dumps into {folder}, not the folder above"),
                None => "Windows' default: at most a small dump, in a folder every program shares".to_string(),
            }
        };
        println!("  {}: {state}", setting.program);
    }
    if action == "status" && settings.iter().any(|setting| !setting.is_ready())
    {
        println!("run `crash-dumps enable` to save the whole memory of a crashed game (asks for administrator rights once)");
    }
    return Ok(());
}

/// `crash-report [--within MINUTES] [--profile NAME] [--game]`: write the
/// report of the latest crash of the game's programs.
pub(super) fn handle_crash_report_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut within = DEFAULT_WITHIN_MINUTES;
    let mut profile = None;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--within" =>
            {
                let value = iter.next().ok_or_else(|| usage_error("--within needs a number of minutes"))?;
                within = value
                    .parse()
                    .map_err(|_| AppError::CommandLine(format!("--within needs a number of minutes, not `{value}`")))?;
            }
            "--profile" => profile = Some(iter.next().ok_or_else(|| usage_error("--profile needs a profile name"))?),
            GAME_FLAG =>
            {
                let Some(value) = iter.next() else
                {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => return Err(AppError::CommandLine(format!("unexpected argument `{other}`"))),
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| "(not named)".to_string());
    let since = unix_now().saturating_sub(within.saturating_mul(60));
    match crate::game_launch::report_crash_since(&game_root, &game_root, &profile, since)
    {
        Some(summary) => println!("{}", summary.message()),
        None => println!("no crash of the game's programs in the last {within} minutes"),
    }
    return Ok(());
}
