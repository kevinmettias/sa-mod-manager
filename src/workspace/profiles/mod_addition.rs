//! Adding a mod to a profile: its load-order slot and the mod config the profile is given.

use super::{Path, AppError, ensure_state, state_directory, read_profile_json, ProfileJson, read_mod_config_json, write_profile_json, ProfileModEntry, PathBuf, safe_name};

pub(super) const LOAD_ORDER_STEP: i32 = 100;

pub(crate) fn add_mod_to_profile_json(
    game_root: &Path,
    profile_name: &str,
    config_path: &Path,
) -> Result<(), AppError>
{
    ensure_state(game_root)?;
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = if profile_path.exists() {
        read_profile_json(&profile_path)?
    } else {
        ProfileJson {
            name: profile_name.to_string(),
            ..Default::default()
        }
    };
    let config_path = named_mod_config(game_root, config_path);
    let config = read_mod_config_json(&config_path)?;
    // A mod the profile already has keeps its place in the load order and its
    // root overrides; adding it again only puts it in the active set.
    if let Some(entry) = profile
        .mods
        .iter_mut()
        .find(|entry| entry.id.eq_ignore_ascii_case(&config.id))
    {
        entry.enabled = true;
        entry.config = config_path;
        return write_profile_json(game_root, &profile);
    }
    // Saturating: a load order set near the integer limit must not wrap the
    // new mod to a negative order, which would load it first.
    let next_order = profile
        .mods
        .iter()
        .map(|entry| entry.load_order)
        .max()
        .unwrap_or(0)
        .saturating_add(LOAD_ORDER_STEP);
    profile.mods.push(ProfileModEntry {
        id: config.id,
        enabled: true,
        load_order: next_order,
        config: config_path,
        ..Default::default()
    });
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return write_profile_json(game_root, &profile);
}

/// The mod config a profile is given: a `mod.json` path, made absolute so the
/// profile finds it from any folder, or the id of a mod imported into this
/// game, as the other profile commands take it.
pub(super) fn named_mod_config(game_root: &Path, named: &Path) -> PathBuf
{
    if !named.is_file()
    {
        let id = safe_name(&named.to_string_lossy());
        let imported = state_directory(game_root).join("mods").join(id).join("mod.json");
        if imported.is_file()
        {
            return imported;
        }
    }
    return std::path::absolute(named).unwrap_or_else(|_| named.to_path_buf());
}
