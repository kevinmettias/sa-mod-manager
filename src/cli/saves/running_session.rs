//! Saves the game is playing on: they are the game's until it has closed.

use crate::prelude::{AppError, Path};
use crate::workspace::is_in_running_session;

/// Refuse to write a file into the save folder of a running session. The game
/// goes on from what it has loaded, and would write over the edit.
pub(crate) fn refuse_running_save(game_root: &Path, save: &Path) -> Result<(), AppError>
{
    return if is_in_running_session(game_root, save)? { Err(running_session_error(save)) } else { Ok(()) };
}

pub(super) fn running_session_error(save: &Path) -> AppError
{
    return AppError::Usage(format!("a session is running on {}; end it before editing its save", save.display()));
}
