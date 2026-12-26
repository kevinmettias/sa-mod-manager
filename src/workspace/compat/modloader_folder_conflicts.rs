//! Assets two or more of a profile's ModLoader folders provide, and the folder each one's run priority picks.

use super::{Path, AppError, indexed_mods, build_content_index, ContentEntry, profile_ignore_entries};

/// Assets two or more of the profile's ModLoader folders provide, each with
/// the winner the profile's own run priorities pick. Every folder is its own
/// sandbox, so these never share a destination and the file conflicts miss
/// them, though ModLoader loads only one copy (or merges a data file).
pub(crate) fn collect_profile_modloader_conflicts(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<crate::planning::ModLoaderConflict>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(game_root, &mods);
    let loader_folders = index.loader_folders();
    let rows: Vec<&ContentEntry> = index
        .entries
        .iter()
        .filter(|entry| return loader_folders.holds(&entry.target))
        .collect();
    let priorities =
        super::super::modloader_priority::profile_modloader_priorities(game_root, profile_name).unwrap_or_default();
    let mut conflicts = crate::planning::modloader_conflicts(&rows, &priorities, loader_folders);
    // A file the profile hides from ModLoader loads from no mod folder: the
    // game keeps its own copy, so no folder wins it.
    let ignored = profile_ignore_entries(game_root, profile_name);
    conflicts.retain(|conflict| !crate::planning::should_skip_file(&ignored, Path::new(&conflict.asset)));
    return Ok(conflicts);
}
