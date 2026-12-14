//! The check that refuses to treat a directory as a game install when no supported game executable is in it.

use super::{Path, AppError};

/// Guard destructive/state-creating operations against a wrong `game_root`.
///
/// Refuses to scaffold manager state or copy files into a directory that does
/// not look like a GTA San Andreas install (no `gta_sa.exe`/`gta-sa.exe`), so a
/// mistyped `--game <path>` or UI game-folder field cannot write into an
/// unrelated directory.
pub(crate) fn ensure_gta_install(game_root: &Path) -> Result<(), AppError>
{
    if crate::game::discover_install_at(game_root).is_some()
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "`{}` does not look like a supported game install (no GTA SA, GTA IV/EFLC, GTA V or Saints Row executable); point --game or the game folder at the real install",
        game_root.display()
    )));
}
