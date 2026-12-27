//! Runtimes the deployed mods need, as the game's package declares them, the ASI loader those need, and folders a priority loader would skip.

use super::{PreflightOutcome, Path, AppError, state_directory, read_profile_json, ProfileModEntry, ModConfigJson, read_mod_config_json, EVIDENCE_LIMIT, BTreeSet, read_modloader_overrides, BTreeMap, ProfileRootOverride, normalize_path};
use crate::capabilities::package_store::InfrastructureRuntimeSpec;
use crate::model::RuntimeCapability;
use crate::planning::{LoaderFolders, LoaderRules};

/// Warn for each package-declared runtime the profile's deployed mods need
/// that the game lacks: only that runtime reads the folder they install into.
/// Without it a run copies the files, and the mods never load.
pub(super) fn push_missing_runtime_warnings(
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
    // A runtime the profile deploys itself (its library imported as a mod) is there while the game runs, though cleanup removes it after. A
    // profile whose content cannot be indexed is reported by its own blocker.
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.infrastructure_spec() else
    {
        return Ok(());
    };
    let folders = super::super::infrastructure::runtime_library_folders(spec);
    let targets = super::super::compat::profile_run_targets(game_root, profile_name).unwrap_or_default();
    let loader_folders = LoaderFolders::of_context(game_root, &context);
    for runtime in &spec.runtimes
    {
        let installed = folders
            .iter()
            .any(|folder| game_root.join(folder).join(&runtime.asi).is_file())
            || super::super::compat::is_deployed_by_run(&targets, &folders, &runtime.asi);
        if installed
        {
            continue;
        }
        let needing: Vec<&str> = deployed
            .iter()
            .filter(|(entry, config)| {
                runtime_needed(runtime, config, &entry.root_overrides, &loader_folders)
            })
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
    if spec.runtime_with(RuntimeCapability::FolderPriorities).is_some()
    {
        push_inherited_skip_warning(outcome, game_root, profile_name, &deployed);
    }
    return Ok(());
}

fn runtime_needed(
    runtime: &InfrastructureRuntimeSpec,
    config: &ModConfigJson,
    overrides: &BTreeMap<String, ProfileRootOverride>,
    loader_folders: &LoaderFolders,
) -> bool
{
    if runtime.capabilities.contains(&RuntimeCapability::FolderPriorities)
    {
        return !crate::planning::modloader_folders_of(config, overrides, loader_folders).is_empty();
    }
    return is_mod_in_runtime_folder(config, overrides, &runtime.folder);
}

/// Every `.asi`, a runtime's own library included, loads only through an ASI
/// loader. On a game without one, none of the plugins a profile deploys loads.
pub(super) fn push_missing_asi_loader_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    deployed: &[(&ProfileModEntry, ModConfigJson)],
    targets: &BTreeSet<String>,
)
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.infrastructure_spec() else
    {
        return;
    };
    let Some(loader) = spec.loader.as_ref() else
    {
        return;
    };
    if super::super::infrastructure::installed_asi_loader(game_root).is_some()
    {
        return;
    }
    let mut needing: Vec<String> = targets
        .iter()
        .filter(|target| target.ends_with(".asi"))
        .map(|target| target.rsplit('/').next().unwrap_or(target).to_string())
        .take(EVIDENCE_LIMIT)
        .collect();
    let loader_folders = LoaderFolders::of_context(game_root, &context);
    for runtime in &spec.runtimes
    {
        // A runtime the game loads itself, such as a hook DLL, needs no ASI loader.
        let needed = runtime.asi.to_ascii_lowercase().ends_with(".asi")
            && deployed
                .iter()
                .any(|(entry, config)| return runtime_needed(runtime, config, &entry.root_overrides, &loader_folders));
        if needed
        {
            needing.push(runtime.name.clone());
        }
    }
    if needing.is_empty()
    {
        return;
    }
    let verb = if needing.len() == 1 { "needs" } else { "need" };
    let markers = if loader.markers.is_empty()
    {
        loader.default_path.clone()
    }
    else
    {
        loader.markers.join(", ")
    };
    outcome.warnings.push(format!(
        "{} {verb} an ASI loader, but there is no ASI loader in this game (looked for {}): no .asi loads until one is installed",
        needing.join(", "),
        markers
    ));
}

/// Warn when the priority loader skips enabled mod folders during a run. The
/// profile a run writes inherits the person's active one, and no child loads a
/// folder its parent ignores or, where the parent loads only the folders it
/// names, leaves out. Every run would copy the mod, and the loader never load it.
pub(super) fn push_inherited_skip_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
    deployed: &[(&ProfileModEntry, ModConfigJson)],
)
{
    let Some(ini) = crate::planning::read_modloader_ini(game_root) else {
        return;
    };
    let loader = LoaderRules::of_game(game_root);
    let Some(profiles) = loader.profiles() else
    {
        return;
    };
    let parent = profiles.managed_parent(&profiles.active(&ini));
    let rules = crate::planning::ModLoaderLoadRules::for_child_of(&ini, &parent);
    // A folder the profile switches off itself is skipped by its own choice.
    let overrides = read_modloader_overrides(&state_directory(game_root), profile_name);
    let loader_folders = LoaderFolders::of_game(game_root);
    let mut skipped: Vec<String> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for (entry, config) in deployed
    {
        for folder in crate::planning::modloader_folders_of(config, &entry.root_overrides, &loader_folders)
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
    let loader_label = loader_folders.label();
    let section_prefix = profiles.section_prefix_of(&parent);
    let cause = if rules.is_excluding()
    {
        format!(
            "sets ExcludeAllMods (itself or through a profile it inherits), so only the folders [{section_prefix}IncludeMods] names load; add them there to load them"
        )
    }
    else
    {
        // The entries to remove, as written: a pattern can name several folders.
        let entries = rules.ignores_naming(&skipped);
        let ini_display = crate::workspace::modloader_layout(game_root)
            .and_then(|layout| layout.config_file)
            .map(|path| {
                return path
                    .strip_prefix(game_root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
            })
            .unwrap_or_else(|| format!("the {loader_label} config"));
        format!(
            "lists them under [{section_prefix}IgnoreMods] as `{}`, and an inherited ignore cannot be undone; remove those entries from {ini_display} to load them",
            entries.join("`, `")
        )
    };
    outcome.warnings.push(format!(
        "{loader_label} will not load {} during a run: your {loader_label} profile `{parent}`, which the run's profile inherits, {cause}",
        labels.join(", ")
    ));
}


/// Whether a mod installs into a runtime's folder or below it.
pub(super) fn is_mod_in_runtime_folder(
    config: &ModConfigJson,
    overrides: &BTreeMap<String, ProfileRootOverride>,
    folder: &str,
) -> bool
{
    let folder = normalize_path(folder);
    return crate::planning::effective_install_roots(&config.install_roots, overrides)
        .iter()
        .any(|root| {
            let target = normalize_path(&root.target);
            let mut segments = target.split('/');
            return folder
                .split('/')
                .all(|expected| segments.next().is_some_and(|segment| segment.eq_ignore_ascii_case(expected)));
        });
}
