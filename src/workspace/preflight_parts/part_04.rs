
/// Warn for each SA runtime the profile's deployed mods need that the game
/// lacks: a ModLoader mod's `modloader/<folder>` is read only by the ModLoader
/// ASI and a CLEO script runs only under the CLEO library. Without them the
/// run copied the files, preflight passed without a word, and the mods never
/// loaded (only `doctor` said the library was missing).
fn push_missing_runtime_warnings(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    let path = state_directory(game_root).join("profiles").join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let deployed: Vec<(&ProfileModEntry, ModConfigJson)> = profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .filter_map(|entry| read_mod_config_json(&entry.config).ok().map(|config| (entry, config)))
        .filter(|(_, config)| crate::planning::is_mod_config_deployable(config))
        .collect();
    // A runtime the profile deploys itself (the CLEO library imported as a
    // mod) is there while the game runs, though cleanup removes it after. A
    // profile whose content cannot be indexed is reported by its own blocker.
    let targets = super::compat::profile_run_targets(game_root, profile_name).unwrap_or_default();
    for runtime in &SA_RUNTIMES
    {
        let installed = ASI_LOADER_FOLDERS
            .iter()
            .any(|folder| game_root.join(folder).join(runtime.asi).is_file())
            || super::compat::is_deployed_by_run(&targets, &ASI_LOADER_FOLDERS, runtime.asi);
        if installed
        {
            continue;
        }
        let needing: Vec<&str> = deployed
            .iter()
            .filter(|(entry, config)| (runtime.needed_by)(config, &entry.root_overrides))
            .map(|(entry, _)| entry.id.as_str())
            .collect();
        if needing.is_empty()
        {
            continue;
        }
        let sample: Vec<&str> = needing.iter().take(EVIDENCE_LIMIT).copied().collect();
        outcome.warnings.push(format!(
            "{} mod(s) install into {}/ (e.g. {}), but {} is not installed in this game (no {}): they will not load until it is",
            needing.len(),
            runtime.folder,
            sample.join(", "),
            runtime.name,
            runtime.asi
        ));
    }
    return Ok(());
}

/// A San Andreas runtime library some mods need, and which of a mod's roots
/// need it.
struct SaRuntime
{
    name: &'static str,
    asi: &'static str,
    folder: &'static str,
    needed_by: fn(&ModConfigJson, &BTreeMap<String, ProfileRootOverride>) -> bool,
}

const SA_RUNTIMES: [SaRuntime; 2] = [
    SaRuntime { name: "ModLoader", asi: "modloader.asi", folder: "modloader", needed_by: is_modloader_mod },
    SaRuntime { name: "CLEO", asi: "CLEO.asi", folder: "CLEO", needed_by: is_cleo_mod },
];

/// Where an ASI loader loads a runtime ASI from, relative to the game root.
const ASI_LOADER_FOLDERS: [&str; 3] = ["", "scripts", "plugins"];

fn is_modloader_mod(config: &ModConfigJson, overrides: &BTreeMap<String, ProfileRootOverride>) -> bool
{
    return !crate::planning::modloader_folders_of(config, overrides).is_empty();
}

fn is_cleo_mod(config: &ModConfigJson, overrides: &BTreeMap<String, ProfileRootOverride>) -> bool
{
    return crate::planning::effective_install_roots(&config.install_roots, overrides)
        .iter()
        .any(|root| {
            let target = normalize_path(&root.target);
            return target.split('/').next().is_some_and(|first| first.eq_ignore_ascii_case("cleo"));
        });
}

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
