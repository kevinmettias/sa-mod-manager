//! Refusing a profile bundle or wrap that a manager export made for another game.

use super::{Path, AppError, GameAdapterId, discover_install_at};

/// Refuse content a manager export made for another game: a profile bundle's
/// or a `.wrap`'s install targets are the folders of the game it names, which
/// `game_root`'s game does not read. Content naming no game, one this build
/// does not know, or a folder no game is detected in is not refused.
pub(crate) fn refuse_content_for_another_game(made_for: Option<&str>, game_root: &Path, what: &str) -> Result<(), AppError>
{
    let made_for = made_for.and_then(GameAdapterId::from_key);
    let (Some(made_for), Some(install)) = (made_for, discover_install_at(game_root)) else {
        return Ok(());
    };
    if made_for == install.adapter
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "this {what} is for {}, and {} is a {} folder; import it into a {} folder",
        made_for.display_name(),
        game_root.display(),
        install.adapter.display_name(),
        made_for.display_name()
    )));
}
