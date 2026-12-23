//! `ui`: open the desktop manager window, including the Steam launch prompt.

use crate::prelude::AppError;
use super::optional_explicit_game_root_from_arguments;

/// `ui --steam-prompt`: the Steam launch shim opens the window to choose what
/// to play.
pub(super) const STEAM_PROMPT_FLAG: &str = "--steam-prompt";

/// The exit code of a window the Steam prompt opened when its Play was used:
/// launch the active profile. The shim's `PLAY_ACTIVE_PROFILE_EXIT_CODE` must
/// equal it; "SA" in ASCII, so no error or crash code is mistaken for it.
pub(super) const STEAM_PROMPT_PLAY_EXIT_CODE: i32 = 0x5341;

pub(super) fn handle_ui_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let opener = if arguments.iter().any(|argument| argument == STEAM_PROMPT_FLAG) {
        crate::ui::UiOpener::SteamPrompt
    } else {
        crate::ui::UiOpener::User
    };
    let arguments = arguments
        .into_iter()
        .filter(|argument| argument != STEAM_PROMPT_FLAG)
        .collect();
    let game_root = optional_explicit_game_root_from_arguments(arguments)?;
    if crate::ui::run_ui(game_root, opener, None)? == crate::ui::UiClosed::PlayActiveProfile
    {
        std::process::exit(STEAM_PROMPT_PLAY_EXIT_CODE);
    }
    return Ok(());
}
