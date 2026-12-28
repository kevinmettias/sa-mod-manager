// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

mod infrastructure_item;
mod mod_config_item;
mod thumbnail_cache;
mod ui_state;
mod ui_tab;

pub(super) use infrastructure_item::InfrastructureItem;
pub(super) use mod_config_item::ModConfigItem;
pub(super) use thumbnail_cache::ThumbnailCache;
pub(super) use ui_state::UiState;
pub(super) use ui_tab::UiTab;

// ambiguity-entry: UI state reload
pub(super) fn load_ui_state(
    game_root: &Path,
    selected_profile_name: &str,
) -> Result<UiState, AppError>
{
    crate::game::ensure_unambiguous_root(game_root)?;
    // A folder without a game that was only looked at stays as it is.
    if state_directory(game_root).is_dir() || crate::game_launch::ensure_supported_install(game_root).is_ok()
    {
        ensure_state(game_root)?;
    }
    let profiles = list_profile_names(game_root)?;
    let active_profile = read_active_profile(game_root);
    let profile_name = if profiles.iter().any(|name| name == selected_profile_name) {
        selected_profile_name
    } else if profiles.iter().any(|name| name == &active_profile) {
        active_profile.as_str()
    } else {
        profiles.first().map(String::as_str).unwrap_or("default")
    };
    let selected_profile = load_profile_for_edit(game_root, profile_name).ok();
    let selected_profile_ref = selected_profile.as_ref();
    let selected_ids = selected_profile_ids(selected_profile_ref);
    let mods = list_mod_configs(game_root, &selected_ids)?;
    let infrastructure = inspect_infrastructure(game_root);
    let state_root = state_directory(game_root);
    let profile_displays = profiles
        .iter()
        .filter_map(|name| {
            let path = state_root
                .join("profiles")
                .join(format!("{name}.json"));
            read_profile_json(&path)
                .ok()
                .map(|profile| (name.clone(), profile_display(&profile)))
        })
        .collect();
    return Ok(UiState {
        profiles,
        profile_displays,
        selected_profile,
        mods,
        infrastructure,
        has_game_program: crate::workspace::has_game_program(game_root),
    });
}

pub(crate) fn list_profile_names(game_root: &Path) -> Result<Vec<String>, AppError>
{
    let profiles_root = state_directory(game_root).join("profiles");
    let mut names = Vec::new();
    if !profiles_root.exists()
    {
        return Ok(names);
    }
    for entry in fs::read_dir(profiles_root)?
    {
        let path = entry?.path();
        if has_extension_equal_to(&path, "json")
        {
            let name = path
                .file_stem()
                .and_then(OsStr::to_str)
                .unwrap_or("default")
                .to_string();
            names.push(name);
        }
    }
    names.sort();
    return Ok(names);
}

fn selected_profile_ids(profile: Option<&ProfileJson>) -> BTreeSet<String>
{
    let mut ids = BTreeSet::new();
    if let Some(profile) = profile
    {
        for entry in &profile.mods
        {
            let entry_id = entry.id.clone();
            ids.insert(entry_id);
        }
    }
    return ids;
}

fn list_mod_configs(
    game_root: &Path,
    selected_ids: &BTreeSet<String>,
) -> Result<Vec<ModConfigItem>, AppError>
{
    let mods_root = state_directory(game_root).join("mods");
    let mut items = Vec::new();
    if !mods_root.exists()
    {
        return Ok(items);
    }
    for entry in fs::read_dir(mods_root)?
    {
        let path = entry?.path().join("mod.json");
        if !path.exists()
        {
            continue;
        }
        let config = read_mod_config_json(&path)?;
        let in_selected_profile = selected_ids.contains(&config.id);
        items.push(ModConfigItem {
            path,
            config,
            in_selected_profile,
        });
    }
    items.sort_by(|left, right| left.config.id.cmp(&right.config.id));
    return Ok(items);
}

/// The runtime checklist the doctor and the `game` command report, so the
/// status panel cannot drift from them.
pub fn inspect_infrastructure(game_root: &Path) -> Vec<InfrastructureItem>
{
    return crate::workspace::inspect_infrastructure(game_root)
        .into_iter()
        .map(|item| InfrastructureItem {
            path: game_root.join(&item.relative),
            label: item.label,
            present: item.present,
        })
        .collect();
}
