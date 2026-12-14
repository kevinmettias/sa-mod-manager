//! Where a restore writes each backed-up file, refusing paths that escape their scope.

use super::{StateBackupTarget, StateBackupFile, PathBuf, AppError, Path, global_paths, is_steam_account_record_name, global_state_base};

pub(in crate::workspace::state_backup) fn destination_for(
    target: StateBackupTarget<'_>,
    file: &StateBackupFile,
) -> Result<PathBuf, AppError>
{
    return match target
    {
        StateBackupTarget::Game(game_root) => game_snapshot_destination(game_root, file),
        StateBackupTarget::Global => global_snapshot_destination(file),
    };
}

/// Resolve a backup entry inside a game snapshot, refusing escapes.
pub(in crate::workspace::state_backup) fn game_snapshot_destination(
    game_root: &Path,
    file: &StateBackupFile,
) -> Result<PathBuf, AppError>
{
    if file.scope != "game"
    {
        return Err(AppError::Usage(format!(
            "state backup entry {} has scope {} in a game snapshot",
            file.path, file.scope
        )));
    }
    let relative = Path::new(&file.path);
    if !crate::reporting::is_contained_relative_path(&file.path)
    {
        return Err(AppError::Usage(format!(
            "state backup path escapes the game root: {}",
            file.path
        )));
    }
    return Ok(game_root.join(relative));
}

/// Resolve a backup entry inside the global state folder.
pub(in crate::workspace::state_backup) fn global_snapshot_destination(file: &StateBackupFile) -> Result<PathBuf, AppError>
{
    if file.scope != "global"
    {
        return Err(AppError::Usage(format!(
            "state backup entry {} has scope {} in a global snapshot",
            file.path, file.scope
        )));
    }
    let listed = global_paths()
        .into_iter()
        .find(|(name, _)| name == &file.path)
        .map(|(_, path)| path);
    // A per-account Steam record is listed only while it exists; a snapshot of
    // one goes back beside the others.
    let path = listed.or_else(|| {
        return is_steam_account_record_name(&file.path)
            .then(global_state_base)
            .flatten()
            .map(|base| base.join(&file.path));
    });
    let Some(path) = path else {
        return Err(AppError::Usage(format!(
            "unknown global state file in backup: {}",
            file.path
        )));
    };
    return Ok(path);
}
