//! `crash-dumps`, `crash-report` and `crash-callers`: whether Windows saves a game's whole memory when it crashes, the report of a game's latest crash, and who called whom on the way to one.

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

/// `crash-callers [DUMP] [--json] [--game]`: who called whom on the way to a crash,
/// the latest one of the game that left a dump when none is named.
pub(super) fn handle_crash_callers_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut dump = None;
    let mut json = false;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter.next().ok_or_else(|| return usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = Some(PathBuf::from(value));
            }
            other if dump.is_none() && !other.starts_with("--") => dump = Some(PathBuf::from(other)),
            other => return Err(AppError::CommandLine(format!("unexpected argument `{other}`"))),
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let (dump, way) = match dump
    {
        Some(dump) =>
        {
            let way = crate::game_launch::way_to_crash(&dump, &game_root).map_err(AppError::Usage)?;
            (dump, way)
        }
        None =>
        {
            let history = crate::workspace::crash_history(&game_root, &crate::workspace::read_active_profile(&game_root))?;
            let latest = history.crashes.into_iter().find_map(|known| {
                if let (Some(place), true) = (&known.known, known.crash.files.dump.is_some() && known.way.is_some() && !json)
                {
                    let function = place.function.as_ref().map(|name| return format!(" ({name})")).unwrap_or_default();
                    println!("{}{function}: {} {}", known.crash.place(), place.means, place.advice);
                }
                return Some((known.crash.files.dump?, known.way?));
            });
            latest.ok_or_else(|| return AppError::Usage("no crash of the game left a dump that can be read; `crash-dumps enable` has Windows keep them".to_string()))?
        }
    };
    if json
    {
        let place = |place: &crate::game_launch::CallPlace| return serde_json::json!({ "place": place.place(), "file": place.module, "offset": place.offset, "mod": place.of_mod });
        let ring = way.ring.as_ref().map(|ring| {
            return serde_json::json!({ "places": ring.places.iter().map(place).collect::<Vec<_>>(), "times": ring.times, "has_used_up_the_stack": ring.has_used_it_up });
        });
        let registers: std::collections::BTreeMap<_, _> = way.registers.iter().cloned().collect();
        return print_json_report(&serde_json::json!({
            "dump": dump.display().to_string(), "instruction": way.instruction, "registers": registers, "ring": ring,
            "callers": way.callers.iter().map(place).collect::<Vec<_>>(), "unknown": way.unknown,
        }));
    }
    println!("{}", dump.display());
    way.in_lines().iter().for_each(|line| println!("{line}"));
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
