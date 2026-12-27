//! Mods already in the game folder: runs still applied, and disabled mods adopted in place.

use super::{PreflightOutcome, Path, state_directory, read_profile_json, EVIDENCE_LIMIT, read_mod_config_json, normalize_path};
use crate::planning::LoaderFolders;

/// Whether a manual payload lives inside an option folder the package has not
/// selected. Such a step applies only if that option is chosen, so it does not
/// make an otherwise empty package deployable today.
/// Name the runs still applied to the game folder. Their mods stay there
/// while another run is prepared over them, so this profile would play with
/// them too. Runs stack (cleanup takes them out newest first), so this warns
/// rather than refuses.
pub(super) fn push_applied_run_warning(outcome: &mut PreflightOutcome, game_root: &Path)
{
    let applied = super::super::gc::applied_runs(game_root);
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
pub(super) fn push_disabled_in_place_warning(outcome: &mut PreflightOutcome, game_root: &Path, profile_name: &str)
{
    let path = state_directory(game_root).join("profiles").join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else {
        return;
    };
    let loader_folders = LoaderFolders::of_game(game_root);
    let loaded: Vec<&str> = profile
        .mods
        .iter()
        .filter(|entry| !entry.enabled && is_loaded_where_it_lies(game_root, &entry.config, &loader_folders))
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

/// Whether a mod's files are the game folder's own outside the priority
/// loader's: its source lies in the game folder (not the manager's state) and
/// a root places it somewhere other than the loader's folder.
pub(super) fn is_loaded_where_it_lies(game_root: &Path, config_path: &Path, loader_folders: &LoaderFolders) -> bool
{
    let Ok(config) = read_mod_config_json(config_path) else {
        return false;
    };
    let Some(source) = config.source_root.as_deref() else {
        return false;
    };
    let in_game = super::super::integrity::is_inside_folder(source, game_root)
        && !crate::reporting::is_in_state_directory(source, game_root);
    let outside_loader = config
        .install_roots
        .iter()
        .any(|root| return root.enabled && !loader_folders.holds(&normalize_path(&root.target)));
    return in_game && outside_loader;
}
