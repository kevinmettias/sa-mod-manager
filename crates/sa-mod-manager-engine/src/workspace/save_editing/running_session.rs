//! Saves the game is playing on: they are the game's until it has closed.

use crate::game_launch::running_install_programs;
use crate::prelude::{AppError, Path, PathBuf};
use crate::workspace::instances::load_instances;
use crate::workspace::is_in_running_session;

/// Refuse to write a file into the save folder of a running session. The game
/// goes on from what it has loaded, and would write over the edit.
pub fn refuse_running_save(game_root: &Path, save: &Path) -> Result<(), AppError>
{
    return if is_in_running_session(game_root, save)? { Err(running_session_error(save)) } else { Ok(()) };
}

/// Refuse to change a save in place while its game runs, however it was started:
/// it can write its own over it at any time. Without its folder, every known
/// install of `package` is looked at.
pub fn refuse_running_game(game_root: Option<&Path>, package: Option<&str>) -> Result<(), AppError>
{
    let running = running_game(game_root, package);
    return running.map_or(Ok(()), |root| {
        return Err(AppError::Usage(format!(
            "the game in {} is running, and it would write its own save over this one; close it first",
            root.display()
        )));
    });
}

/// The install of a game that runs at this moment.
pub fn running_game(game_root: Option<&Path>, package: Option<&str>) -> Option<PathBuf>
{
    let roots: Vec<PathBuf> = match game_root
    {
        Some(root) => vec![root.to_path_buf()],
        None => load_instances()
            .into_iter()
            .filter(|install| return package.is_none_or(|package| return install.adapter == package))
            .map(|install| return PathBuf::from(install.root))
            .collect(),
    };
    return roots.into_iter().find(|root| return !running_install_programs(root).is_empty());
}

pub fn running_session_error(save: &Path) -> AppError
{
    return AppError::Usage(format!("a session is running on {}; end it before editing its save", save.display()));
}
