//! The No mods choice: starting the game unmodded inside a kill-on-close job.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use super::{Configuration, ResolvedCommand, JobGuard, fail, append_log, has_pending_journal, CREATE_NO_WINDOW};
use super::last_profile_launch::launch_error_text;

pub(super) fn run_vanilla(configuration: &Configuration, resolved: &ResolvedCommand) -> i32
{
    // A run a killed session left applied keeps its mods in the game folder,
    // so the game would start modded. The manager takes it out first.
    if has_pending_journal(&configuration.game_root)
        && let Err(message) = recover_applied_runs(configuration)
    {
        return fail(Some(configuration), &message);
    }
    if let Err(message) = validate_launch_policy(configuration, resolved)
    {
        return fail(Some(configuration), &message);
    }
    back_up_saves(configuration);
    let _job = JobGuard::new().ok();
    let mut command = Command::new(&resolved.executable);
    command
        .args(&resolved.arguments)
        .current_dir(&configuration.game_root);
    let mut child = match command.spawn()
    {
        Ok(child) => child,
        Err(error) => {
            return fail(Some(configuration), &format!(
                "could not start {}: {error}",
                resolved.executable.display()
            ));
        }
    };
    if let Some(job) = _job.as_ref()
    {
        job.assign(child.id());
    }
    append_log(&format!("game started as process {}", child.id()));
    let started = std::time::Instant::now();
    return match child.wait()
    {
        Ok(status) =>
        {
            let code = status.code().unwrap_or(1);
            append_log(&format!(
                "game exited with {code} after {}s",
                started.elapsed().as_secs()
            ));
            code
        }
        Err(error) =>
        {
            fail(Some(configuration), &format!("the game process could not be waited for: {error}"))
        }
    };
}

/// Ask the manager to run package-declared launch validation before starting
/// the unmodded game, so the shim cannot bypass a package launch policy.
fn validate_launch_policy(
    configuration: &Configuration,
    resolved: &ResolvedCommand,
) -> Result<(), String>
{
    let mut command = Command::new(&configuration.manager);
    command
        .arg("launch-check")
        .arg("--game")
        .arg(&configuration.game_root)
        .arg("--executable")
        .arg(&resolved.executable)
        .arg("--");
    command
        .args(&resolved.arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    let output = command
        .output()
        .map_err(|error| format!("could not start the manager to validate the launch: {error}"))?;
    append_log(&format!("launch-check exited with {}", output.status.code().unwrap_or(1)));
    if output.status.success()
    {
        return Ok(());
    }
    return Err(format!(
        "the launch was refused by a package launch policy\n\n{}",
        launch_error_text(&String::from_utf8_lossy(&output.stderr))
    ));
}

/// How long the game waits for the backup of its saves. One that takes longer
/// waits for something itself, such as a drive that is not there.
const BACKUP_TIME: std::time::Duration = std::time::Duration::from_secs(30);

/// Keep the saves as they are before the game starts, as a launch with mods
/// does: the game saves over them all the same. It starts without a backup too;
/// the log then says why there is none.
fn back_up_saves(configuration: &Configuration)
{
    let outcome = backup_of_saves(configuration).unwrap_or_else(|error| return format!("the saves are not backed up: {error}"));
    append_log(&outcome);
}

/// What the manager says of the backup it made, or that it needed none.
fn backup_of_saves(configuration: &Configuration) -> Result<String, String>
{
    let mut child = Command::new(&configuration.manager)
        .args(["saves", "snapshot", "--before-launch", "--game"])
        .arg(&configuration.game_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|error| format!("the manager could not be started: {error}"))?;
    let started = std::time::Instant::now();
    // What it says fits into the pipes, so it does not wait for a reader.
    while child.try_wait().map_err(|error| format!("the manager could not be waited for: {error}"))?.is_none()
    {
        if started.elapsed() > BACKUP_TIME
        {
            let _ = child.kill();
            return Err(format!("it was not done after {}s, so it was ended and the game started", BACKUP_TIME.as_secs()));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let output = child.wait_with_output().map_err(|error| format!("the manager's answer could not be read: {error}"))?;
    if !output.status.success()
    {
        return Err(launch_error_text(&String::from_utf8_lossy(&output.stderr)).trim().to_string());
    }
    let answer = String::from_utf8_lossy(&output.stdout).trim().to_string();
    return Ok(format!("backup of the saves before the game: {}", answer.strip_prefix("snapshot: ").unwrap_or(&answer)));
}

/// Run the manager's `recover` for the game: it rolls back the runs left
/// applied, or refuses (the game is running, a rollback failed) with the
/// reason on stderr.
fn recover_applied_runs(configuration: &Configuration) -> Result<(), String>
{
    let output = Command::new(&configuration.manager)
        .arg("recover")
        .arg("--game")
        .arg(&configuration.game_root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| format!("could not start the manager to clean up the run left in the game folder: {error}"))?;
    append_log(&format!("recover exited with {}", output.status.code().unwrap_or(1)));
    if output.status.success()
    {
        return Ok(());
    }
    return Err(format!(
        "a run is still applied to the game folder and could not be cleaned up, so the game was not started without mods\n\n{}",
        launch_error_text(&String::from_utf8_lossy(&output.stderr))
    ));
}
