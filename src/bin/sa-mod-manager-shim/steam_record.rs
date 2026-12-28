//! What became of this start, noted in the manager's record of the game at Steam.

use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use super::{Configuration, CREATE_NO_WINDOW, append_log};

/// Let the manager look at the game's figures at Steam and at the launch log now:
/// it keeps what it finds there, and the log is shortened some day. Without this
/// a time with only the window open would look like play until the next look.
/// Nobody waits for it, and nothing that goes wrong has a part in the launch.
pub(super) fn note_start(configuration: &Configuration) -> Option<Child>
{
    let mut command = Command::new(&configuration.manager);
    command
        .args(["steam", "history", "--game"])
        .arg(&configuration.game_root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    return match command.spawn()
    {
        Ok(child) => Some(child),
        Err(error) =>
        {
            append_log(&format!("this start is not noted beside Steam's figures: {error}"));
            None
        }
    };
}
