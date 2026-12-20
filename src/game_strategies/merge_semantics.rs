//! Merge semantics: which game-resource files an adapter's loader merges by record or reads by name from a mod folder.

use crate::prelude::normalize_path;

/// Whether a game with ModLoader-style runtime mechanics reads this data file
/// by name from a mod folder; package metadata selects the runtime.
pub(crate) fn is_loose_loader_data_file_with(uses_modloader_runtime: bool, path: &str) -> bool
{
    if !uses_modloader_runtime
    {
        return false;
    }
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    return crate::planning::is_mergeable_game_resource_file(path)
        || crate::constants::is_package_override_only_loader_data(&name);
}

/// Whether a target under `modloader/<folder>/` is a shared game resource the
/// conflict strategy merges by record.
pub(crate) fn has_game_resource_file_merge_with(
    strategy: crate::game::ConflictStrategy,
    target: &str,
) -> bool
{
    if !strategy.merges_game_resources()
    {
        return false;
    }
    let normalized = normalize_path(target).to_ascii_lowercase();
    let mut segments = normalized.split('/');
    if segments.next() != Some("modloader")
    {
        return false;
    }
    let Some(folder) = segments.next() else
    {
        return false;
    };
    if folder.is_empty() || folder.starts_with('.')
    {
        return false;
    }
    return crate::planning::is_mergeable_game_resource_file(&normalized);
}
