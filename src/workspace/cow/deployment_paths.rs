//! Where a profile's deployment folder, environment root and manifest live.

use super::{Path, PathBuf, state_directory, safe_name};

pub(super) fn deployment_directory(game_root: &Path, profile: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("deployments")
        .join(safe_name(profile));
}

pub(crate) fn environment_root(game_root: &Path, profile: &str) -> PathBuf
{
    return deployment_directory(game_root, profile).join("root");
}

pub(super) fn manifest_path(game_root: &Path, profile: &str) -> PathBuf
{
    return deployment_directory(game_root, profile).join("environment.json");
}

/// Whether the profile's deployment folder holds a built environment. Its
/// root appears only when a build renames staging into place, after writing
/// the manifest, so a manifest without a root is a build that never finished.
/// A failed build leaves the folder behind without one; trashing that debris
/// as an "environment" batch made pruning (which keeps the newest batches)
/// delete the real previous environment instead.
pub(super) fn has_environment_hold(game_root: &Path, profile: &str) -> bool
{
    return environment_root(game_root, profile).exists();
}

/// The active profile's built environment root when it exists, otherwise the
/// install root itself. Codecs read effective game files from this folder.
pub(crate) fn active_environment_root(game_root: &Path) -> PathBuf
{
    let profile = crate::workspace::read_active_profile(game_root);
    let root = environment_root(game_root, &profile);
    if root.is_dir()
    {
        return root;
    }
    return game_root.to_path_buf();
}
