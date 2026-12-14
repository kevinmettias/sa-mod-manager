//! Refusals of a dev source: the game folder, the manager's own state, or a subpath that escapes the working folder.

use crate::prelude::{AppError, normalize_path, state_directory};
use std::path::Path;

/// Refuse a dev source a run must never copy from: the game folder, or a
/// folder that holds it (a run would copy the whole game into it, the
/// manager's journals and backups included), or a folder of the manager's own
/// state.
pub(super) fn refuse_game_as_dev_source(source: &Path, game_root: &Path) -> Result<(), AppError>
{
    let game = std::path::absolute(game_root).unwrap_or_else(|_| game_root.to_path_buf());
    let state = state_directory(&game);
    let key = |path: &Path| path.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    let holds_game = key(source) == key(&game) || super::super::integrity::is_inside_folder(&game, source);
    if holds_game
    {
        return Err(AppError::Usage(format!(
            "dev source {} is the game folder or holds it; a run would copy the game into itself. Link the mod's own working folder",
            source.display()
        )));
    }
    let in_state = key(source) == key(&state) || super::super::integrity::is_inside_folder(source, &state);
    if in_state
    {
        return Err(AppError::Usage(format!(
            "dev source {} is in the manager's own state folder; link the mod's own working folder",
            source.display()
        )));
    }
    return Ok(());
}

pub(super) fn relative_source_subpath(value: &str) -> Result<String, AppError>
{
    let normalized = normalize_path(value);
    if normalized.is_empty()
    {
        return Ok(".".to_string());
    }
    if normalized.split('/').any(|part| part == "..")
    {
        return Err(AppError::Usage(format!(
            "dev source subpath `{value}` escapes the working folder"
        )));
    }
    return Ok(normalized);
}
