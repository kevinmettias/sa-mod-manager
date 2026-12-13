
/// Warn when the profile deploys into `modloader/` and the game has no
/// ModLoader to read it: the run copied the files, preflight passed without a
/// word, and the mods never loaded. The ASI is looked for where an ASI loader
/// loads it from.
fn push_missing_modloader_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    let installed = MODLOADER_ASI_FOLDERS
        .iter()
        .any(|folder| game_root.join(folder).join("modloader.asi").is_file());
    if installed
    {
        return Ok(());
    }
    let path = state_directory(game_root).join("profiles").join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let mut modloader_mods: Vec<String> = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        let deploys_to_modloader = crate::planning::is_mod_config_deployable(&config)
            && !crate::planning::modloader_folders_of(&config, &entry.root_overrides).is_empty();
        if deploys_to_modloader
        {
            modloader_mods.push(entry.id.clone());
        }
    }
    if modloader_mods.is_empty()
    {
        return Ok(());
    }
    let sample: Vec<&str> = modloader_mods.iter().take(EVIDENCE_LIMIT).map(String::as_str).collect();
    outcome.warnings.push(format!(
        "{} mod(s) install into modloader/ (e.g. {}), but ModLoader is not installed in this game (no modloader.asi): they will not load until it is",
        modloader_mods.len(),
        sample.join(", ")
    ));
    return Ok(());
}

/// Where an ASI loader loads `modloader.asi` from, relative to the game root.
const MODLOADER_ASI_FOLDERS: [&str; 3] = [".", "scripts", "plugins"];

/// Whether a manual payload lives inside an option folder the package has not
/// selected. Such a step applies only if that option is chosen, so it does not
/// make an otherwise empty package deployable today.
fn is_payload_inside_unselected_option(config: &ModConfigJson, payload: &ManualPayload) -> bool
{
    let path = normalize_path(&payload.path).to_ascii_lowercase();
    let selected: BTreeSet<String> = config
        .included_options
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .collect();
    return config.available_options.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        !option.is_empty() && !selected.contains(&option) && is_path_option_match(&path, &option)
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
}

#[cfg(test)]
mod preflight_tests_extra;
