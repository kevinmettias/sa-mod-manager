//! A profile's enabled, deployable mods and the game files a run of them deploys.

use super::{BTreeMap, BTreeSet, is_runtime_layer_file, Path, AppError, state_directory, read_profile_json, read_mod_config_json, build_content_index, IndexedMod};

/// GTA IV hazards visible from content alone: a mod-provided `commandline.txt`
/// (replaces the player's launch flags), a replaced `GTAIV.exe` (version swap),
/// and whole-file `update.rpf` replacements (no merge with loose overlays).
/// Whether a run of the profile puts `name` in one of `folders` (relative to
/// the game root, `""` for the root itself). A loader imported as a mod is
/// there while the game runs, though cleanup removes it between runs. A
/// loader proxy is never copied by a run, so it counts only on disk.
pub(crate) fn is_deployed_by_run(targets: &BTreeSet<String>, folders: &[&str], name: &str) -> bool
{
    if is_runtime_layer_file(Path::new(name))
    {
        return false;
    }
    let name = name.to_ascii_lowercase();
    return folders.iter().any(|folder| {
        let target = if folder.is_empty()
        {
            name.clone()
        }
        else
        {
            format!("{folder}/{name}")
        };
        return targets.contains(&target);
    });
}

pub(super) fn profile_ids(game_root: &Path, profile_name: &str) -> Result<BTreeSet<String>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    // The mods a run deploys; an unreadable mod.json is kept (preflight
    // reports it separately), one the run skips is not.
    return Ok(profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .filter(|entry| {
            read_mod_config_json(&entry.config)
                .map(|config| crate::planning::is_mod_config_deployable(&config))
                .unwrap_or(true)
        })
        .map(|entry| entry.id.clone())
        .collect());
}

/// Every game-relative path a run of the profile deploys, lowercased, for a
/// check that asks whether the run itself puts a file in place.
pub(crate) fn profile_run_targets(game_root: &Path, profile_name: &str) -> Result<BTreeSet<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(game_root, &mods);
    return Ok(index.entries.iter().map(|entry| entry.target.to_ascii_lowercase()).collect());
}

/// The mod that each file is from which a run of the profile deploys. The files are relative to the game
/// and lowercased.
pub(crate) fn mods_of_files(game_root: &Path, profile_name: &str) -> Result<BTreeMap<String, String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(game_root, &mods);
    let owned = index.entries.iter().filter_map(|entry| return Some((entry.target.replace('\\', "/").to_lowercase(), entry.deployed_winner()?.to_string())));
    return Ok(owned.collect());
}

/// The mods a run of the profile deploys, in deployment order.
pub(super) fn indexed_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
{
    return crate::planning::read_ordered_profile(game_root, profile_name)?.indexed_mods();
}
