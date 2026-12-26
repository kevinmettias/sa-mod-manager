//! A profile's enabled mods in deployment order and their content index with its winners applied.

use crate::planning::{ContentIndex, IndexedMod, build_content_index};
use crate::prelude::AppError;
use std::path::Path;

/// The content index of a profile's mods (from [`profile_mods`]) with the
/// profile's winners applied, so each entry's winner is the provider a run
/// deploys.
pub(crate) fn profile_content_index(
    game_root: &Path,
    profile_name: &str,
    mods: &[IndexedMod],
) -> Result<ContentIndex, AppError>
{
    let mut index = build_content_index(game_root, mods);
    let profile_winner_map_value = super::super::compat::profile_winner_map(game_root, profile_name);
    index.apply_winner_rules(&profile_winner_map_value?);
    return Ok(index);
}

/// The mods a run of the profile deploys with their roots, in deployment order.
pub(crate) fn profile_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
{
    return crate::planning::read_ordered_profile(game_root, profile_name)?.indexed_mods();
}
