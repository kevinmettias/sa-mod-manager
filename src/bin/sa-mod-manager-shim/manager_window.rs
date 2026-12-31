//! The manager's window: opened to choose what to play, or to have the map beside the
//! game. It is no part of the game for Steam, so it stays open when Play is pressed.

use std::ffi::OsStr;
use std::os::windows::process::CommandExt;
use std::process::Command;
use super::{Configuration, run_last_profile, fail, CREATE_NO_WINDOW, append_log};
use super::outside_steam::start_outside_steam;
use super::play_signal::{wait_for_either, wait_for_play};

/// What `sa-mod-manager ui --steam-prompt` exits with when it had to close for
/// its Play: launch the active profile. Equal to the manager's
/// `STEAM_PROMPT_PLAY_EXIT_CODE`.
pub(super) const PLAY_ACTIVE_PROFILE_EXIT_CODE: i32 = 0x5341;

const STEAM_PROMPT_FLAG: &str = "--steam-prompt";

/// What came of the manager window that the prompt opened.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum WindowAnswer
{
    /// Closed with nothing to launch.
    Done,
    /// Its Play made a profile active: launch it. The window may still be open.
    Play,
}

/// Open the manager window to choose what to play, and launch the active profile
/// exactly as "Last profile" does once its Play is used. The game is started here
/// and not by the window: Steam's session then ends with the game.
pub(super) fn run_manager(configuration: &Configuration) -> i32
{
    return match ask_manager_window(configuration)
    {
        Ok(WindowAnswer::Play) => run_last_profile(configuration),
        Ok(WindowAnswer::Done) => 0,
        Err(message) => fail(Some(configuration), &message),
    };
}

/// Launch the active profile, with the manager's map open beside the game. The
/// game starts all the same when the window cannot be opened.
pub(super) fn run_last_profile_with_map(configuration: &Configuration) -> i32
{
    open_map_beside(configuration);
    return run_last_profile(configuration);
}

/// Open the manager's window on the map outside of Steam's count. The game
/// starts all the same when the window cannot be opened.
pub(super) fn open_map_beside(configuration: &Configuration)
{
    match start_window(configuration, &["--map"])
    {
        Ok(window) => append_log(&format!("the map opened as process {}", window.id)),
        Err(reason) => append_log(&format!("the map could not be opened beside the game: {reason}")),
    }
}

/// Open the phone map alone, in a console window of its own that shows its
/// address and QR code, outside of Steam's count. Nothing of the manager's
/// window is on the screen. The phone map ends when this launcher ends.
pub(super) fn start_phone(configuration: &Configuration)
{
    let launcher = std::process::id().to_string();
    let arguments: Vec<&OsStr> = vec![
        "phone".as_ref(),
        "--game".as_ref(),
        configuration.game_root.as_os_str(),
        "--stop-with".as_ref(),
        launcher.as_ref(),
    ];
    match super::outside_steam::start_outside_steam_in_console(&configuration.manager, &arguments)
    {
        Ok(phone) => append_log(&format!("the phone map opened as process {}", phone.id)),
        Err(reason) => append_log(&format!("the phone map could not be opened: {reason}")),
    }
}

/// Start the window outside of Steam's count, with this process as its launcher.
fn start_window(configuration: &Configuration, more: &[&str]) -> Result<super::outside_steam::Outsider, String>
{
    let launcher = std::process::id().to_string();
    let mut arguments: Vec<&OsStr> = vec!["ui".as_ref(), "--game".as_ref(), configuration.game_root.as_os_str()];
    arguments.extend([STEAM_PROMPT_FLAG, "--opened-by", &launcher].map(OsStr::new));
    arguments.extend(more.iter().map(|word| return OsStr::new(*word)));
    return start_outside_steam(&configuration.manager, &arguments);
}

/// Open the window, and wait until its Play is pressed or it is closed.
pub(super) fn ask_manager_window(configuration: &Configuration) -> Result<WindowAnswer, String>
{
    let Some(play) = wait_for_play() else
    {
        return ask_window_that_closes(configuration);
    };
    let window = match start_window(configuration, &[])
    {
        Ok(window) => window,
        Err(reason) =>
        {
            append_log(&format!("the manager's window cannot stay open beside the game: {reason}"));
            return ask_window_that_closes(configuration);
        }
    };
    append_log(&format!("manager window opened as process {}", window.id));
    let started = std::time::Instant::now();
    return match wait_for_either(&[play.0, window.process.0])
    {
        Some(0) =>
        {
            append_log(&format!("Play was pressed in the manager window after {}s; it stays open", started.elapsed().as_secs()));
            Ok(WindowAnswer::Play)
        }
        Some(_) => answer_of_closed(window.exit_code().unwrap_or(1), started),
        None => Err("the mod manager window could not be waited for".to_string()),
    };
}

/// The window as a child of this process, for a computer without a desktop shell.
/// Steam counts it as the game, so it has to close before the game can start.
fn ask_window_that_closes(configuration: &Configuration) -> Result<WindowAnswer, String>
{
    let mut command = Command::new(&configuration.manager);
    command
        .arg("ui")
        .arg("--game")
        .arg(&configuration.game_root)
        .arg(STEAM_PROMPT_FLAG)
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not open the mod manager: {error}"))?;
    append_log(&format!("manager window opened as process {}", child.id()));
    let started = std::time::Instant::now();
    let status = child
        .wait()
        .map_err(|error| format!("the mod manager window could not be waited for: {error}"))?;
    return answer_of_closed(status.code().unwrap_or(1), started);
}

fn answer_of_closed(code: i32, started: std::time::Instant) -> Result<WindowAnswer, String>
{
    append_log(&format!("manager window closed with {code} after {}s", started.elapsed().as_secs()));
    return match code
    {
        PLAY_ACTIVE_PROFILE_EXIT_CODE => Ok(WindowAnswer::Play),
        0 => Ok(WindowAnswer::Done),
        other => Err(format!("the mod manager window closed with exit code {other}")),
    };
}
