//! Which save set and save roots a VFS launch runs with.

use super::{Path, PathBuf, resolve_save_policy, SavePolicyOverrides, discover_save_root_for_adapter};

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

#[cfg(windows)]
pub(super) fn save_roots_for_profile(
    game_root: &Path,
    profile_name: &str,
) -> Option<Vec<(String, PathBuf)>>
{
    let policy = resolve_save_policy(
        game_root,
        profile_name,
        &SavePolicyOverrides::default(),
    );
    let root = policy
        .save_root
        .clone()
        .or_else(|| discover_save_root_for_adapter(policy.adapter, None).ok())?;
    return Some(vec![("saves".to_string(), root)]);
}
