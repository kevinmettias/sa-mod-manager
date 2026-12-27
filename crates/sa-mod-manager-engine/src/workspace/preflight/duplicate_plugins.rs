//! Plugins a run deploys where two loaders, or two folders of one loader, would load them twice.

use super::{PreflightOutcome, Path, BTreeMap, BTreeSet};
use crate::capabilities::package_store::InfrastructureRuntimeSpec;
use crate::planning::LoaderFolders;

/// A plugin in two places a loader reads is loaded twice.
pub(super) const MIN_DUPLICATE_LOCATIONS: usize = 2;

/// Warn for each plugin a run deploys that would load twice. The package's
/// declared loader search folders and runtime folders decide where a plugin
/// of each extension loads from; one plugin in two of those places (put there
/// by the run, or a copy the game already has) runs twice: the classic crash
/// at start-up, or a script's effect doubled. A copy the run replaces in place
/// is one copy.
pub(super) fn push_duplicate_plugin_warnings(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.infrastructure_spec() else
    {
        return;
    };
    let plugin_folders: Vec<String> = spec
        .loader
        .as_ref()
        .map(|loader| loader.search_folders.clone())
        .unwrap_or_default();
    let targets = super::super::compat::profile_run_targets(game_root, profile_name).unwrap_or_default();
    let loader_folders = LoaderFolders::of_context(game_root, &context);
    let mut locations: BTreeMap<String, PluginCopies> = BTreeMap::new();
    for target in &targets
    {
        let Some(location) = plugin_load_location(target, &plugin_folders, &spec.runtimes, &loader_folders) else {
            continue;
        };
        locations
            .entry(location.name.clone())
            .or_insert_with(|| PluginCopies { loader_folders: location.loader_folders, folders: BTreeSet::new() })
            .folders
            .insert(location.folder);
    }
    for (name, copies) in &mut locations
    {
        for folder in &copies.loader_folders
        {
            let present = game_root.join(folder).join(name.as_str()).is_file();
            if present
            {
                copies.folders.insert(folder.clone());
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
pub(super) struct PluginCopies
{
    pub(super) loader_folders: Vec<String>,
    pub(super) folders: BTreeSet<String>,
}

/// A deployed plugin's place: the folder a loader reads it from and its name.
pub(super) struct PluginLocation
{
    pub(super) loader_folders: Vec<String>,
    pub(super) folder: String,
    pub(super) name: String,
}

/// The folders of the runtimes that load a file of this name: those declaring
/// a component role whose suffix it has.
fn runtime_folders(lower: &str, runtimes: &[InfrastructureRuntimeSpec]) -> Vec<String>
{
    return runtimes
        .iter()
        .filter(|runtime| {
            return crate::settings::component_rules().iter().any(|rule| {
                let is_loaded_role = rule
                    .role
                    .as_ref()
                    .is_some_and(|role| runtime.load_roles.contains(role));
                return is_loaded_role
                    && rule
                        .suffixes
                        .iter()
                        .any(|suffix| lower.ends_with(&suffix.to_ascii_lowercase()));
            });
        })
        .map(|runtime| runtime.folder.replace('\\', "/").to_ascii_lowercase())
        .collect();
}

/// Where a loader reads a deployed plugin from, when it reads it at all: one
/// of the package-declared folders for its extension, or a mod's folder of
/// the priority loader.
pub(super) fn plugin_load_location(
    target: &str,
    plugin_folders: &[String],
    runtimes: &[InfrastructureRuntimeSpec],
    priority_loader: &LoaderFolders,
) -> Option<PluginLocation>
{
    let lower = target.to_ascii_lowercase();
    let folders = if crate::parsing::component_rule_matches_role(&lower, "plugin")
    {
        plugin_folders.to_vec()
    }
    else
    {
        runtime_folders(&lower, runtimes)
    };
    let is_loadable = !folders.is_empty()
        || crate::parsing::component_rule_matches_role(&lower, "plugin")
        || crate::declared_names::has_script_extension(&lower);
    if !is_loadable
    {
        return None;
    }
    let (folder, name) = target.rsplit_once('/').unwrap_or(("", target));
    let folder_lower = folder.to_ascii_lowercase();
    let loader_folder = folders.iter().any(|candidate| candidate == folder || candidate == &folder_lower);
    let in_mod_folder = priority_loader.below(folder).is_some_and(|below| return !below.is_empty());
    return (loader_folder || in_mod_folder).then(|| PluginLocation {
        loader_folders: folders,
        folder: folder.to_string(),
        name: name.to_string(),
    });
}
