//! Plugins a run deploys where two loaders, or two folders of one loader, would load them twice.

use super::{PreflightOutcome, Path, BTreeMap, BTreeSet, ASI_LOADER_FOLDERS};

/// A plugin in two places a loader reads is loaded twice.
pub(super) const MIN_DUPLICATE_LOCATIONS: usize = 2;

/// Warn for each plugin a run deploys that would load twice. The ASI loader
/// reads ASIs from the game folder, `scripts/` and `plugins/`; CLEO runs the
/// scripts in `CLEO/`; ModLoader loads both from any of its mod folders. One
/// plugin in two of those places (put there by the run, or a copy the game
/// already has) runs twice: the classic crash at start-up, or a script's
/// effect doubled. A copy the run replaces in place is one copy.
pub(super) fn push_duplicate_plugin_warnings(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let targets = super::super::compat::profile_run_targets(game_root, profile_name).unwrap_or_default();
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
pub(super) struct PluginCopies
{
    pub(super) loader_folders: &'static [&'static str],
    pub(super) folders: BTreeSet<String>,
}

/// The folders on disk a loader reads one kind of plugin from, besides any
/// folder of the ModLoader tree. Targets are case-folded.
pub(super) struct PluginLoadFolders
{
    pub(super) extension: &'static str,
    pub(super) folders: &'static [&'static str],
}

pub(super) const PLUGIN_LOAD_FOLDERS: [PluginLoadFolders; 2] = [
    PluginLoadFolders { extension: ".asi", folders: &ASI_LOADER_FOLDERS },
    PluginLoadFolders { extension: ".cs", folders: &["cleo"] },
];

/// A deployed plugin's place: the folder a loader reads it from and its name.
pub(super) struct PluginLocation<'a>
{
    pub(super) loader_folders: &'static [&'static str],
    pub(super) folder: &'a str,
    pub(super) name: &'a str,
}

/// Where a loader reads a deployed plugin from, when it reads it at all: one
/// of its own folders, or a folder inside the ModLoader tree.
pub(super) fn plugin_load_location(target: &str) -> Option<PluginLocation<'_>>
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
