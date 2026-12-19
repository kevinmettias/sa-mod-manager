//! Merge semantics: which game-resource files an adapter's loader merges by record or reads by name from a mod folder.

use crate::game::GameAdapterId;
use crate::prelude::normalize_path;

impl GameAdapterId
{
    /// Whether this adapter's runtime merges a shared game-resource file by
    /// record instead of letting one copy win. San Andreas is the only in-scope
    /// game with ModLoader's std.data mergers, and they apply only inside the
    /// `modloader/<folder>/` sandbox; a loose-placement adapter copies one
    /// winner per target, so a shared `.ide` or `handling.cfg` there is an
    /// override, not a merge.
    pub(crate) fn has_game_resource_file_merge(self, target: &str) -> bool
    {
        return has_game_resource_file_merge_with(self.conflict_strategy(), target);
    }

    /// Whether the game's loader reads this file by its name from anywhere in a
    /// mod folder, so a loose copy is mod content even outside `data/`: San
    /// Andreas' ModLoader std.data finds `handling.cfg`, `carcols.dat` and every
    /// `.ide` that way, as std.stream finds a loose `.dff`.
    pub(crate) fn is_loose_loader_data_file(self, path: &str) -> bool
    {
        return is_loose_loader_data_file_with(self.has_sa_runtime_mechanics(), path);
    }
}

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
        || OVERRIDE_ONLY_LOADER_DATA.contains(&name.as_str());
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

/// San Andreas data files `ModLoader` reads by name from a mod folder without
/// merging them: the highest-priority copy wins. A weather mod is often its
/// `timecyc.dat` alone.
pub(super) const OVERRIDE_ONLY_LOADER_DATA: [&str; 2] = ["timecyc.dat", "popcycle.dat"];
