//! Fallback game-root detection: last used instance, an install above the executable or working directory, then the working directory.

use super::{PathBuf, env, Path, game_executable_path};

pub(super) struct DefaultGameRoot
{
    pub(super) path: PathBuf,
    pub(super) source: &'static str,
}

/// The fallback game root when nothing was explicitly configured: the last
/// registered game instance, then the install found by walking up from our own
/// executable/working directory, then the working directory. Running the manager
/// from inside the game folder is no longer required.
pub(super) fn resolved_default_game_root() -> DefaultGameRoot
{
    if let Some(root) = crate::workspace::last_used_instance_root()
    {
        return DefaultGameRoot { path: root, source: "instance" };
    }
    if let Some(root) = detect_game_root()
    {
        return DefaultGameRoot { path: root, source: "detected" };
    }
    return DefaultGameRoot {
        path: env::current_dir().unwrap_or_default(),
        source: "cwd",
    };
}

pub(super) fn detect_game_root() -> Option<PathBuf>
{
    let mut starts = Vec::new();
    if let Ok(exe) = env::current_exe()
    {
        starts.push(exe);
    }
    if let Ok(cwd) = env::current_dir()
    {
        starts.push(cwd);
    }
    return starts.iter().find_map(|start| game_root_at_or_above(start));
}

/// Nearest ancestor of `start` (inclusive) that holds a game executable a
/// loaded package recognizes, or `None` if none of them do.
pub(super) fn game_root_at_or_above(start: &Path) -> Option<PathBuf>
{
    let mut dir = Some(start);
    while let Some(candidate) = dir
    {
        if game_executable_path(candidate).is_some()
        {
            return Some(candidate.to_path_buf());
        }
        dir = candidate.parent();
    }
    return None;
}
