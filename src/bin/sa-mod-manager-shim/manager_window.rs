//! The Open manager choice: the `ui --steam-prompt` window and launching what its Play chose.

use std::os::windows::process::CommandExt;
use std::process::Command;
use super::{Configuration, run_last_profile, fail, CREATE_NO_WINDOW, append_log};

/// What `sa-mod-manager ui --steam-prompt` exits with when its Play was
/// used: launch the active profile. Equal to the manager's
/// `STEAM_PROMPT_PLAY_EXIT_CODE`.
pub(super) const PLAY_ACTIVE_PROFILE_EXIT_CODE: i32 = 0x5341;

/// How the manager window the prompt opened was closed.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum WindowClosed
{
    /// Closed with nothing to launch.
    Done,
    /// Its Play made a profile active: launch it.
    Play,
}

/// Open the manager window to choose what to play, then launch the active
/// profile exactly as "Last profile" does if its Play was used. Steam
/// counts every process this prompt starts as the game: a game started
/// from the window itself left Steam showing the game as running until the
/// window closed, and Steam's Stop on that window never finished.
pub(super) fn run_manager(configuration: &Configuration) -> i32
{
    return match open_manager_window(configuration)
    {
        Ok(WindowClosed::Play) => run_last_profile(configuration),
        Ok(WindowClosed::Done) => 0,
        Err(message) => fail(Some(configuration), &message),
    };
}

/// Run `ui --steam-prompt` and wait for the window to close. It runs
/// outside the kill-on-close job, so a tool started from it outlives it.
pub(super) fn open_manager_window(configuration: &Configuration) -> Result<WindowClosed, String>
{
    let mut command = Command::new(&configuration.manager);
    command
        .arg("ui")
        .arg("--game")
        .arg(&configuration.game_root)
        .arg("--steam-prompt")
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not open the mod manager: {error}"))?;
    append_log(&format!("manager window opened as process {}", child.id()));
    let started = std::time::Instant::now();
    let status = child
        .wait()
        .map_err(|error| format!("the mod manager window could not be waited for: {error}"))?;
    let code = status.code().unwrap_or(1);
    append_log(&format!(
        "manager window closed with {code} after {}s",
        started.elapsed().as_secs()
    ));
    return match code
    {
        PLAY_ACTIVE_PROFILE_EXIT_CODE => Ok(WindowClosed::Play),
        0 => Ok(WindowClosed::Done),
        other => Err(format!("the mod manager window closed with exit code {other}")),
    };
}
