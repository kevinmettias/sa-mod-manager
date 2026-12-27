//! The Last profile choice: the manager's `launch-active`, and the error box when it fails.

use std::os::windows::process::CommandExt;
use std::process::Command;
use super::{Configuration, show_error, fail, CREATE_NO_WINDOW, append_log};

/// The manager reads this as the process whose exit ends the game: the
/// manager's `game_launch::STOP_WITH_PID_VARIABLE`, which this binary cannot import.
const STOP_WITH_PID_VARIABLE: &str = "SA_MOD_MANAGER_STOP_WITH_PID";

pub(super) fn run_last_profile(configuration: &Configuration) -> i32
{
    return match launch_active_profile(configuration)
    {
        Ok((0, _)) => 0,
        Ok((code, error_text)) =>
        {
            if error_text.trim().is_empty()
            {
                // The manager launched the game and returned its exit code;
                // no stderr means the launch itself worked and the game
                // died. Saying "could not be launched" sends the user to
                // the wrong place.
                show_error(
                    Some(configuration),
                    "The game exited unexpectedly",
                    &format!(
                        "The active profile was launched, but the game exited with code {code}.\n\nRun `{} last-run --game \"{}\"` for the latest session and log tails.",
                        configuration.manager.display(),
                        configuration.game_root.display()
                    ),
                );
            }
            else
            {
                show_error(
                    Some(configuration),
                    "The active profile could not be launched",
                    &truncate(&launch_error_text(&error_text), 4000),
                );
            }
            code
        }
        Err(message) => fail(Some(configuration), &message),
    };
}

/// The manager's error report as a Steam player reads it: without the word the
/// title of the window says already, and without the hint to run the
/// command-line help, which a launch from Steam has no use for.
pub(super) fn launch_error_text(stderr: &str) -> String
{
    let report = stderr.strip_prefix("error: ").unwrap_or(stderr);
    return report
        .lines()
        .filter(|line| !line.trim_start().starts_with("run `sa-mod-manager help`"))
        .collect::<Vec<_>>()
        .join("\n");
}

/// Run the manager's `launch-active` for the game and wait for it: the
/// exit code and what the manager wrote to stderr (its error report).
pub(super) fn launch_active_profile(configuration: &Configuration) -> Result<(i32, String), String>
{
    let mut command = Command::new(&configuration.manager);
    command
        .arg("launch-active")
        .arg("--game")
        .arg(&configuration.game_root)
        // Captured for the error dialog; wait_with_output drains it while
        // waiting, so a long session cannot fill the pipe.
        .stderr(std::process::Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    // Not in a kill-on-close job: Steam's Stop ends this process, and a job
    // ended the manager with it before it could take the run back out of the
    // game folder. The manager watches this process instead and ends the game
    // itself when it goes, then cleans up.
    command.env(STOP_WITH_PID_VARIABLE, std::process::id().to_string());
    let child = command
        .spawn()
        .map_err(|error| format!("could not launch the active profile: {error}"))?;
    append_log(&format!("launch-active started as process {}", child.id()));
    let started = std::time::Instant::now();
    let output = child
        .wait_with_output()
        .map_err(|error| format!("the manager process failed: {error}"))?;
    let code = output.status.code().unwrap_or(1);
    append_log(&format!(
        "launch-active exited with {code} after {}s",
        started.elapsed().as_secs()
    ));
    return Ok((code, String::from_utf8_lossy(&output.stderr).to_string()));
}

pub(super) fn truncate(text: &str, limit: usize) -> String
{
    if text.chars().count() <= limit
    {
        return text.to_string();
    }
    return text.chars().take(limit).collect::<String>() + "\n...";
}
