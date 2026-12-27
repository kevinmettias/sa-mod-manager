//! `logs` and `last-run`: the log tail and the latest run's outcome.

use crate::prelude::{AppError, collect_doctor_report, fs, PathBuf, print_last_run, state_directory};
use super::{optional_game_root_from_raw_arguments, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, default_game_root_path};

/// How many trailing log lines a report quotes.
pub(super) const LOG_TAIL_LINES: usize = 40;

pub(super) fn handle_logs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    let log_path = state_directory(&game_root)
        .join("logs")
        .join("sa-mod-manager.log");
    println!("log: {}", log_path.display());
    match fs::read_to_string(&log_path)
    {
        Ok(text) => print_log_tail(&text),
        Err(_) => println!("(no diagnostics logged yet for this game folder)"),
    }
    return Ok(());
}

pub(super) fn print_log_tail(text: &str)
{
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(LOG_TAIL_LINES);
    if start > 0
    {
        println!("... ({} earlier lines)", start);
    }
    for line in lines.iter().skip(start)
    {
        println!("{line}");
    }
}

pub(super) fn handle_last_run_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if json
    {
        let report = collect_doctor_report(&game_root)?;
        let value = serde_json::json!({
            "journal": report.latest_journal,
            "outcome": report.last_run,
            "environment_root": report.environment_root,
            "environment_session": report.latest_session,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize last run: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    return print_last_run(&game_root);
}
