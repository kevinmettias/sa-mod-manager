//! Whether the save folders of a session can be written now: they can be reached, and no other session uses them.

use super::super::save_sets::{FolderHolder, is_reachable};
use super::locks::{has_root_locks, other_user};
use super::{AppError, Path, PathBuf, SaveRootLocks, SaveSession, root_lock_directory, session_folders, source_roots};

/// What a recovery finds before it touches anything.
pub(super) enum FolderAccess
{
    /// The folders are the session's, locked for it.
    Free,
    /// Not now, and why. The session stays as it is.
    Wait(String),
    /// While this install was gone, another played in the folder and left its
    /// own saves there.
    TakenOver(PathBuf),
}

pub(super) fn folder_access(game_root: &Path, session: &SaveSession) -> Result<FolderAccess, AppError>
{
    let named = session_folders(session);
    let folders: Vec<&Path> = named.iter().map(|(_, folder)| return folder.as_path()).collect();
    if let Some(folder) = folders.iter().find(|folder| return !is_reachable(folder))
    {
        return Ok(FolderAccess::Wait(format!("the save folder {} cannot be reached", folder.display())));
    }
    if let Some(user) = other_user(game_root, &session.session_id, &folders)
    {
        return Ok(FolderAccess::Wait(format!(
            "the save folder is used by save session `{}` of {}",
            user.session_id,
            user.game_root.display()
        )));
    }
    if has_root_locks(game_root, session)
    {
        return Ok(FolderAccess::Free);
    }
    if let Some(install) = folders.iter().find_map(|folder| return FolderHolder::recorded_by_another(game_root, folder))
    {
        return Ok(FolderAccess::TakenOver(install));
    }
    return Ok(
        match SaveRootLocks::acquire(&root_lock_directory(game_root), game_root, &session.session_id, &source_roots(&named))
        {
            Ok(locks) =>
            {
                locks.keep();
                FolderAccess::Free
            }
            Err(err) => FolderAccess::Wait(err.to_string()),
        },
    );
}
