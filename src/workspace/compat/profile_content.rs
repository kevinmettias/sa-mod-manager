//! A profile's enabled, deployable mods and the game files a run of them deploys.

use super::{BTreeSet, is_runtime_layer_file, Path, AppError, state_directory, read_profile_json, read_mod_config_json, build_content_index, IndexedMod, effective_install_roots};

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
    let index = build_content_index(&mods);
    return Ok(index.entries.iter().map(|entry| entry.target.to_ascii_lowercase()).collect());
}

pub(super) fn indexed_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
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
        // A mod the run skips copies nothing: it is no provider and no winner.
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
