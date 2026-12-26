//! Which save set and save roots a VFS launch runs with.

use super::{AppError, Path, PathBuf, resolve_save_policy, SavePolicyOverrides};

/// Per-run save-set precedence: an unmanaged launch has none, an explicit
/// selection wins, otherwise the profile binding applies (and the caller may
/// then create the default vault).
#[cfg(windows)]
pub(super) fn pick_save_set(
    saves: SaveManagement,
    requested: Option<&str>,
    bound: Option<String>,
) -> Option<String>
{
    if !saves.is_managed()
    {
        return None;
    }
    if let Some(name) = requested
    {
        return Some(name.to_string());
    }
    return bound;
}

/// Whether a launch manages save sets at all.
#[derive(Clone, Copy)]
pub(super) enum SaveManagement
{
    Managed,
    Unmanaged,
}

impl SaveManagement
{
    pub(super) fn is_managed(self) -> bool
    {
        return matches!(self, SaveManagement::Managed);
    }
}

/// The live save roots a launch manages: `None` when it manages none, or when
/// the game has no save folder yet. A save strategy that cannot say where the
/// saves are is an error, because the launch would play on them unprotected.
#[cfg(windows)]
pub(super) fn save_roots_for_launch(
    game_root: &Path,
    profile_name: &str,
    saves: SaveManagement,
) -> Result<Option<Vec<(String, PathBuf)>>, AppError>
{
    if !saves.is_managed()
    {
        return Ok(None);
    }
    let policy = resolve_save_policy(
        game_root,
        profile_name,
        &SavePolicyOverrides::default(),
    );
    let root = policy.save_root.folder()?;
    return Ok(root.map(|root| return vec![("saves".to_string(), root.to_path_buf())]));
}
