//! A profile's enabled mods in load order and their content index with the profile's winner rules applied.

use crate::planning::{
    ContentIndex, IndexedMod, build_content_index, effective_install_roots,
};
use crate::prelude::{
    AppError, read_mod_config_json, read_profile_json,
    state_directory,
};
use std::path::Path;

/// The content index of a profile's mods (from [`profile_mods`]) with the
/// profile's `winners` rules applied, so each entry's winner is the provider a
/// run deploys.
pub(crate) fn profile_content_index(
    game_root: &Path,
    profile_name: &str,
    mods: &[IndexedMod],
) -> Result<ContentIndex, AppError>
{
    let mut index = build_content_index(mods);
    let profile_winner_map_value = super::super::compat::profile_winner_map(game_root, profile_name);
    index.apply_winner_rules(&profile_winner_map_value?);
    return Ok(index);
}

/// The profile's enabled mods with their roots, in load order.
pub(crate) fn profile_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&path)?;
    profile.mods.retain(|entry| entry.enabled);
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let skip_files = crate::planning::profile_skip_files(&profile);
    let mut indexed = Vec::new();
    for entry in profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        // A mod the run skips copies nothing: it provides no config.
        if !crate::planning::is_mod_config_deployable(&config)
        {
            continue;
        }
        let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        indexed.push(IndexedMod {
            id: config.id,
            skip_files: skip_files.clone(),
            source_root,
            roots,
        });
    }
    return Ok(indexed);
}
