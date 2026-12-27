//! Folders and files under the game state directory that are never control state.

use super::Path;

pub(super) fn is_blocked_directory(path: &Path, state: &Path) -> bool
{
    let Ok(relative) = path.strip_prefix(state) else {
        return true;
    };
    let relative = relative.to_string_lossy().replace('\\', "/");
    let mut parts = relative.split('/');
    let first = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    if matches!(
        first,
        "library"
            | "backups"
            | "backup-store"
            | "base-backups"
            | "bootstrap-backups"
            // What bootstrap-install put into the game folder: like a
            // journal, it describes the game, not a choice to roll back.
            | "bootstrap-installs"
            | "deployments"
            | "trash"
            | "save-backups"
            | "sessions"
            | "journals"
            | "pending-runs"
            | "cache"
            | "logs"
            | "tmp"
            | "staging"
            | "vfs-overwrite"
            | "state-backups"
            | "downloads"
    )
    {
        return true;
    }
    if first == "save-sets" && second == "objects"
    {
        return true;
    }
    if first == "update" && matches!(second, "cache" | "detections" | "checks" | "downloads")
    {
        return true;
    }
    return false;
}

pub(super) fn is_blocked_file(path: &Path, state: &Path) -> bool
{
    let Ok(relative) = path.strip_prefix(state) else {
        return true;
    };
    let name = relative
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    // Lock files (run.lock, install.lock, save.lock) coordinate live processes;
    // they are never control state. Restoring one would resurrect a lock (an
    // install.lock blocks every install as "unrecovered"), and a held run.lock
    // cannot even be read on Windows.
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if name.ends_with(".log")
        || name.ends_with(".tmp")
        || name.ends_with(".lock")
        || name.contains(".staging-")
        || name.contains(".sa-tmp")
    {
        return true;
    }
    return false;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use sa_mod_manager_packages::world_map::calibration::calibration_path;

    #[test]
    fn what_the_user_placed_on_the_map_is_control_state_and_a_cache_is_not()
    {
        let game = Path::new("X:/game");
        let state = crate::prelude::state_directory(game);
        let placed = calibration_path(game);
        assert!(placed.parent().is_some_and(|folder| return !is_blocked_directory(folder, &state)));
        assert!(!is_blocked_file(&placed, &state));
        assert!(is_blocked_directory(&state.join("cache"), &state));
    }
}
