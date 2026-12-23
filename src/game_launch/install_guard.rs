//! The check that refuses to treat a directory as a game install when no supported game executable is in it.

use super::{Path, AppError};

/// Guard destructive/state-creating operations against a wrong `game_root`.
///
/// Refuses to scaffold manager state or copy files into a directory no loaded
/// package recognizes as a game install, so a mistyped `--game <path>` or UI
/// game-folder field cannot write into an unrelated directory.
// ambiguity-entry: supported install guard
pub(crate) fn ensure_supported_install(game_root: &Path) -> Result<(), AppError>
{
    crate::game::ensure_unambiguous_root(game_root)?;
    if crate::game::game_root_is_recognized(game_root)
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "`{}` does not look like a supported game install (no loaded package recognizes a declared game executable); point --game or the game folder at the real install and install or configure its game package",
        game_root.display()
    )));
}
