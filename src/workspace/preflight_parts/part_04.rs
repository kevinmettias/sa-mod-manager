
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
    push_missing_asi_loader_warning(outcome, game_root, &deployed, &targets);
    push_inherited_modloader_skip_warning(outcome, game_root, profile_name, &deployed);
    return Ok(());
}

/// Every `.asi`, ModLoader's and CLEO's included, loads only through an ASI
/// loader. A profile deploying plugins onto a game without one passed
/// preflight, and none of them ever loaded.
fn push_missing_asi_loader_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    deployed: &[(&ProfileModEntry, ModConfigJson)],
    targets: &BTreeSet<String>,
)
{
    if super::infrastructure::installed_asi_loader(game_root).is_some()
    {
        return;
    }
    let mut needing: Vec<String> = targets
        .iter()
        .filter(|target| target.ends_with(".asi"))
        .map(|target| target.rsplit('/').next().unwrap_or(target).to_string())
        .take(EVIDENCE_LIMIT)
        .collect();
    for runtime in &SA_RUNTIMES
    {
        let needed = deployed.iter().any(|(entry, config)| (runtime.needed_by)(config, &entry.root_overrides));
        if needed
        {
            needing.push(runtime.name.to_string());
        }
    }
    if needing.is_empty()
    {
        return;
    }
    let verb = if needing.len() == 1 { "needs" } else { "need" };
    outcome.warnings.push(format!(
        "{} {verb} an ASI loader, but there is no ASI loader in this game (Silent's keeps the game's vorbisFile.dll as vorbisHooked.dll; the Ultimate ASI Loader is a proxy such as dinput8.dll): no .asi loads until one is installed",
        needing.join(", ")
    ));
}

/// Warn when ModLoader skips enabled mod folders during a run. The run's
/// ModLoader profile inherits the user's active one, and ModLoader adds a
/// parent's IgnoreMods to its child's: no child loads a folder its parent
/// ignores. A parent's `ExcludeAllMods` is inherited too, and then only the
/// folders its IncludeMods name load. Either way every run copied the mod and
/// ModLoader never loaded it.
fn push_inherited_modloader_skip_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
    deployed: &[(&ProfileModEntry, ModConfigJson)],
)
{
    let Some(ini) = crate::planning::read_modloader_ini(game_root) else {
        return;
    };
    let active = crate::planning::modloader_active_profile(&ini);
    let parent = crate::planning::modloader_managed_parent(&active);
    let rules = crate::planning::ModLoaderLoadRules::for_child_of(&ini, &parent);
    // A folder the profile switches off itself is skipped by its own choice.
    let overrides = read_modloader_overrides(&state_directory(game_root), profile_name);
    let mut skipped: Vec<String> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for (entry, config) in deployed
    {
        for folder in crate::planning::modloader_folders_of(config, &entry.root_overrides)
        {
            let switched_off = overrides
                .iter()
                .any(|(name, priority)| *priority <= 0 && name.eq_ignore_ascii_case(&folder));
            if rules.skips(&folder) && !switched_off
            {
                labels.push(format!("{folder} ({})", entry.id));
                skipped.push(folder);
            }
        }
    }
    if skipped.is_empty()
    {
        return;
    }
    let cause = if rules.is_excluding()
    {
        format!(
            "sets ExcludeAllMods (itself or through a profile it inherits), so only the folders [Profiles.{parent}.IncludeMods] names load; add them there to load them"
        )
    }
    else
    {
        // The entries to remove, as written: a pattern can name several folders.
        let entries = rules.ignores_naming(&skipped);
        format!(
            "lists them under [Profiles.{parent}.IgnoreMods] as `{}`, and an inherited ignore cannot be undone; remove those entries from modloader/modloader.ini to load them",
            entries.join("`, `")
        )
    };
    outcome.warnings.push(format!(
        "ModLoader will not load {} during a run: your ModLoader profile `{parent}`, which the run's profile inherits, {cause}",
        labels.join(", ")
    ));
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

/// A plugin in two places a loader reads is loaded twice.
const MIN_DUPLICATE_LOCATIONS: usize = 2;

/// Warn for each plugin a run deploys that would load twice. The ASI loader
/// reads ASIs from the game folder, `scripts/` and `plugins/`; CLEO runs the
/// scripts in `CLEO/`; ModLoader loads both from any of its mod folders. One
/// plugin in two of those places (put there by the run, or a copy the game
/// already has) runs twice: the classic crash at start-up, or a script's
/// effect doubled. A copy the run replaces in place is one copy.
fn push_duplicate_plugin_warnings(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let targets = super::compat::profile_run_targets(game_root, profile_name).unwrap_or_default();
    let mut locations: BTreeMap<String, PluginCopies> = BTreeMap::new();
    for target in &targets
    {
        let Some(location) = plugin_load_location(target) else {
            continue;
        };
        locations
            .entry(location.name.to_string())
            .or_insert_with(|| PluginCopies { loader_folders: location.loader_folders, folders: BTreeSet::new() })
            .folders
            .insert(location.folder.to_string());
    }
    for (name, copies) in &mut locations
    {
        for folder in copies.loader_folders
        {
            let present = game_root.join(folder).join(name.as_str()).is_file();
            if present
            {
                copies.folders.insert((*folder).to_string());
            }
        }
        if copies.folders.len() < MIN_DUPLICATE_LOCATIONS
        {
            continue;
        }
        let places: Vec<String> = copies
            .folders
            .iter()
            .map(|folder| if folder.is_empty() { "the game folder".to_string() } else { format!("{folder}/") })
            .collect();
        outcome.warnings.push(format!(
            "{name} loads twice: after the run it is in {}, and every copy loads (a crash at start-up, or its effect doubled); keep one",
            places.join(" and ")
        ));
    }
}

/// Where one plugin will be: the folders its loader reads on disk, and the
/// folders the run and the game put copies in.
struct PluginCopies
{
    loader_folders: &'static [&'static str],
    folders: BTreeSet<String>,
}

/// The folders on disk a loader reads one kind of plugin from, besides any
/// folder of the ModLoader tree. Targets are case-folded.
struct PluginLoadFolders
{
    extension: &'static str,
    folders: &'static [&'static str],
}

const PLUGIN_LOAD_FOLDERS: [PluginLoadFolders; 2] = [
    PluginLoadFolders { extension: ".asi", folders: &ASI_LOADER_FOLDERS },
    PluginLoadFolders { extension: ".cs", folders: &["cleo"] },
];

/// A deployed plugin's place: the folder a loader reads it from and its name.
struct PluginLocation<'a>
{
    loader_folders: &'static [&'static str],
    folder: &'a str,
    name: &'a str,
}

/// Where a loader reads a deployed plugin from, when it reads it at all: one
/// of its own folders, or a folder inside the ModLoader tree.
fn plugin_load_location(target: &str) -> Option<PluginLocation<'_>>
{
    let kind = PLUGIN_LOAD_FOLDERS.iter().find(|kind| target.ends_with(kind.extension))?;
    let (folder, name) = target.rsplit_once('/').unwrap_or(("", target));
    let loader_folder = kind.folders.contains(&folder);
    let in_modloader = folder.split('/').next() == Some("modloader") && folder.contains('/');
    return (loader_folder || in_modloader).then_some(PluginLocation {
        loader_folders: kind.folders,
        folder,
        name,
    });
}

/// Whether a manual payload lives inside an option folder the package has not
/// selected. Such a step applies only if that option is chosen, so it does not
/// make an otherwise empty package deployable today.
/// Name the runs still applied to the game folder. Their mods stay there
/// while another run is prepared over them, so this profile would play with
/// them too. Runs stack (cleanup takes them out newest first), so this warns
/// rather than refuses.
fn push_applied_run_warning(outcome: &mut PreflightOutcome, game_root: &Path)
{
    let applied = super::gc::applied_runs(game_root);
    if applied.is_empty()
    {
        return;
    }
    let (runs, their, them) = if applied.len() == 1 { ("a run is", "its", "it") } else { ("runs are", "their", "them") };
    outcome.warnings.push(format!(
        "{runs} still applied to the game folder ({}); {their} mods stay there and this profile would play with them: clean {them} up first with `cleanup-run`, newest first",
        applied.join(", ")
    ));
}

/// Name disabled mods whose files lie in the game folder where they were
/// adopted. A run copies nothing for them either way, so the game goes on
/// loading them however the profile sets them. A `ModLoader` folder is the
/// exception: a run's `IgnoreMods` tells `ModLoader` to skip a disabled one.
fn push_disabled_in_place_warning(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let path = state_directory(game_root).join("profiles").join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else {
        return;
    };
    let loaded: Vec<&str> = profile
        .mods
        .iter()
        .filter(|entry| !entry.enabled && is_loaded_where_it_lies(game_root, &entry.config))
        .map(|entry| entry.id.as_str())
        .collect();
    if loaded.is_empty()
    {
        return;
    }
    let sample: Vec<&str> = loaded.iter().take(EVIDENCE_LIMIT).copied().collect();
    outcome.warnings.push(format!(
        "{} disabled mod(s) lie in the game folder where they were adopted ({}); a run cannot leave them out, so the game still loads them: move their files out of the game folder to stop that",
        loaded.len(),
        sample.join(", ")
    ));
}

/// Whether a mod's files are the game folder's own outside `ModLoader`: its
/// source lies in the game folder (not the manager's state) and a root
/// places it somewhere other than `modloader/`.
fn is_loaded_where_it_lies(game_root: &Path, config_path: &Path) -> bool
{
    let Ok(config) = read_mod_config_json(config_path) else {
        return false;
    };
    let Some(source) = config.source_root.as_deref() else {
        return false;
    };
    let in_game = super::integrity::is_inside_folder(source, game_root)
        && !crate::reporting::is_in_state_directory(source, game_root);
    let outside_modloader = config.install_roots.iter().any(|root| {
        let target = normalize_path(&root.target).to_ascii_lowercase();
        return root.enabled && target != "modloader" && !target.starts_with("modloader/");
    });
    return in_game && outside_modloader;
}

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
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
    include!("sections/part_27.rs");
    include!("sections/part_28.rs");
    include!("sections/part_29.rs");
    include!("sections/part_30.rs");
    include!("sections/part_31.rs");
    include!("sections/part_32.rs");
}

#[cfg(test)]
mod preflight_tests_extra;
