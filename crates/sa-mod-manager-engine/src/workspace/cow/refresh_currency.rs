//! Whether a refreshed modloader.ini makes the environment what a fresh build would, or why it still needs a rebuild.

use crate::model::CowEntryKind;
use crate::planning::DeploymentExecution;
use super::archive_edits::{first_outdated_archive, placed_overlay};
use super::placement_steps::{PlacementStep, StepAction, resolve_steps};
use super::{Path, CowManifest, AppError, environment_status, state_directory, safe_name, read_profile_json, collect_run_plan_including_runtime, environment_root, BTreeMap, relative_string, entry_key, CowEntry, sha256_file, BTreeSet, PathBuf, base_relative_key, is_skipping_base_modloader};

/// What a refresh makes of a built environment: the `ModLoader` folders it
/// holds that the profile no longer places, which the refreshed ini switches
/// off, and why the environment still needs a rebuild, if it does.
pub(super) struct RefreshCurrency
{
    pub(super) ignore_folders: Vec<String>,
    pub(super) rebuild_reason: Option<String>,
}

impl RefreshCurrency
{
    pub(super) fn stale(reason: String) -> Self
    {
        return Self {
            ignore_folders: Vec::new(),
            rebuild_reason: Some(reason),
        };
    }
}

/// Whether re-rendering `modloader.ini` makes the environment what a fresh
/// build would make it. Every file the profile places now must already be
/// there, from the same mod and with the same bytes; every other mod file
/// must sit in a `ModLoader` folder no placed file uses, so `IgnoreMods` can
/// switch it off. Patched files and files used in place are built from the
/// game and the patches, so a change to them needs a rebuild.
pub(super) fn refresh_currency(game_root: &Path, profile_name: &str, manifest: &CowManifest) -> Result<RefreshCurrency, AppError>
{
    if environment_status(game_root, profile_name)?.game_version_changed
    {
        return Ok(RefreshCurrency::stale("the game version changed since the build".to_string()));
    }
    if super::status::is_deployment_strategy_changed(game_root, manifest)
    {
        return Ok(RefreshCurrency::stale(
            "the game's package deploys mod files differently since the build".to_string(),
        ));
    }
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path)?;
    if !crate::planning::parse_profile_patches(&profile.extra)?.is_empty()
    {
        return Ok(RefreshCurrency::stale(
            "the profile patches files, and a build patches them from their sources".to_string(),
        ));
    }
    let plan = collect_run_plan_including_runtime(game_root, profile_name)?;
    let steps = DeploymentExecution::for_game(game_root)
        .and_then(|deployment| return resolve_steps(&deployment, game_root, &plan.placements));
    let steps = match steps
    {
        Ok(steps) => steps,
        Err(err) => return Ok(RefreshCurrency::stale(format!("a build would be refused: {err}"))),
    };
    let planned = match planned_files(&steps)
    {
        Ok(planned) => planned,
        Err(reason) => return Ok(RefreshCurrency::stale(reason)),
    };
    let merged = match super::semantic_merges::merges_by_entry_key(game_root, profile_name)
    {
        Ok(merged) => merged,
        Err(err) => return Ok(RefreshCurrency::stale(format!("a build would be refused: {err}"))),
    };
    if let Some(reason) = first_outdated_archive(&steps, merged.values(), manifest)?
    {
        return Ok(RefreshCurrency::stale(reason));
    }
    let placed = placed_overlay(manifest);
    let recorded = effective_overlay(&placed);
    if let Some(reason) = first_unbuilt_placement(&planned, &recorded, &merged)?
    {
        return Ok(RefreshCurrency::stale(reason));
    }
    let runtime_ini_key = crate::workspace::modloader_layout(game_root)
        .and_then(|layout| layout.config_file)
        .map(|path| {
            return path
                .strip_prefix(game_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
        });
    let loader_folders = crate::planning::LoaderFolders::of_game(game_root);
    let ignore_folders = match leftover_modloader_folders(
        &planned,
        &recorded,
        runtime_ini_key.as_deref(),
        &loader_folders,
    )
    {
        Ok(folders) => folders,
        Err(reason) => return Ok(RefreshCurrency::stale(reason)),
    };
    let in_place = InPlaceCheck {
        game_root,
        environment: &environment_root(game_root, profile_name),
        manifest,
        in_place: &plan.in_place,
        loader_folders: &loader_folders,
    };
    if let Some(reason) = changed_in_place_file(&in_place)
    {
        return Ok(RefreshCurrency::stale(reason));
    }
    return Ok(RefreshCurrency {
        ignore_folders,
        rebuild_reason: None,
    });
}

/// One file the profile places, by its game-relative path.
pub(super) struct PlannedFile<'a>
{
    pub(super) path: String,
    pub(super) placement: &'a super::super::run_plan::RunPlanPlacement,
}

/// The file each game-relative path ends up holding: a later placement to a
/// path overwrites an earlier one, as the build copies them in order. Files
/// the strategy leaves out, or puts into an archive, hold no path.
pub(super) fn planned_files<'a>(
    steps: &[PlacementStep<'a>],
) -> Result<BTreeMap<String, PlannedFile<'a>>, String>
{
    let mut planned = BTreeMap::new();
    for step in steps
    {
        match step.action
        {
            StepAction::LeaveOut | StepAction::EditArchive(_) => continue,
            StepAction::Outside =>
            {
                return Err(format!(
                    "`{}` places {} outside the game folder",
                    step.placement.mod_id,
                    step.relative.display()
                ));
            }
            StepAction::Copy | StepAction::Link | StepAction::Missing =>
            {}
        }
        let path = relative_string(&step.relative);
        planned.insert(entry_key(&path), PlannedFile { path, placement: step.placement });
    }
    return Ok(planned);
}

/// The manifest's last entry for each path: the file the environment holds.
pub(super) fn effective_overlay(overlay: &[CowEntry]) -> BTreeMap<String, &CowEntry>
{
    return overlay.iter().map(|entry| (entry_key(&entry.path), entry)).collect();
}

/// The first placed file the environment does not hold as the build would
/// copy it now: missing, from another mod, or with other bytes. A file the
/// build merges holds the merged bytes instead of its mod's own.
pub(super) fn first_unbuilt_placement(
    planned: &BTreeMap<String, PlannedFile<'_>>,
    recorded: &BTreeMap<String, &CowEntry>,
    merged: &BTreeMap<String, crate::workspace::DeployableMerge>,
) -> Result<Option<String>, AppError>
{
    for (key, file) in planned
    {
        let mod_id = file.placement.mod_id.as_str();
        let built = recorded
            .get(key)
            .filter(|entry| entry.kind == CowEntryKind::Overlay && entry.mod_id.as_deref() == Some(mod_id));
        let Some(entry) = built else {
            return Ok(Some(format!("{} from `{mod_id}` is not in the environment", file.path)));
        };
        if !file.placement.source.is_file()
        {
            return Ok(Some(format!("{} from `{mod_id}` lost its source", file.path)));
        }
        let built_hash = match merged.get(key).filter(|deployable| return deployable.winner == mod_id)
        {
            Some(deployable) => deployable.merge.sha256.clone(),
            None => sha256_file(&file.placement.source)?,
        };
        if entry.sha256.as_deref() != Some(built_hash.as_str())
        {
            return Ok(Some(format!("{} from `{mod_id}` changed since the build", file.path)));
        }
    }
    return Ok(None);
}

/// The `ModLoader` folders holding mod files the profile no longer places,
/// which `IgnoreMods` switches off. A leftover file anywhere else stays
/// loaded, and one in a folder a placed file also uses cannot be switched
/// off on its own: either needs a rebuild.
pub(super) fn leftover_modloader_folders(
    planned: &BTreeMap<String, PlannedFile<'_>>,
    recorded: &BTreeMap<String, &CowEntry>,
    runtime_ini_key: Option<&str>,
    loader_folders: &crate::planning::LoaderFolders,
) -> Result<Vec<String>, String>
{
    let used: BTreeSet<String> = loader_folders
        .mod_folders_of_files(planned.values().map(|file| return file.path.as_str()))
        .into_iter()
        .map(|folder| return folder.to_lowercase())
        .collect();
    let mut folders: BTreeMap<String, String> = BTreeMap::new();
    let leftovers = recorded
        .iter()
        .filter(|(key, entry)| is_unplaced_mod_file(key, entry, planned, runtime_ini_key));
    for (_, entry) in leftovers
    {
        let owner = entry
            .mod_id
            .as_deref()
            .map_or_else(|| "a patch".to_string(), |id| format!("`{id}`"));
        let Some(folder) = loader_folders.mod_folder_of_file(&entry.path) else {
            return Err(format!(
                "{} from {owner} is no longer placed, and outside a {} mod folder it still loads",
                entry.path,
                loader_folders.label()
            ));
        };
        if used.contains(&folder.to_lowercase())
        {
            return Err(format!(
                "{} from {owner} is no longer placed, and its folder {folder} holds files the profile places",
                entry.path
            ));
        }
        folders.insert(folder.to_lowercase(), folder);
    }
    return Ok(folders.into_values().collect());
}


/// Whether a file the environment holds is a copy the profile no longer
/// places, rather than the manager's own ini or a file never copied.
pub(super) fn is_unplaced_mod_file(
    key: &str,
    entry: &CowEntry,
    planned: &BTreeMap<String, PlannedFile<'_>>,
    runtime_ini_key: Option<&str>,
) -> bool
{
    let is_runtime_ini = runtime_ini_key.is_some_and(|ini| key.eq_ignore_ascii_case(ini));
    let is_copied = entry.kind == CowEntryKind::Overlay && !is_runtime_ini;
    return is_copied && !planned.contains_key(key);
}

/// The files a profile uses where they lie, and the environment that copied
/// them from the game folder.
pub(super) struct InPlaceCheck<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) environment: &'a Path,
    pub(super) manifest: &'a CowManifest,
    pub(super) in_place: &'a [PathBuf],
    pub(super) loader_folders: &'a crate::planning::LoaderFolders,
}

/// The first file used in place whose environment copy no longer matches:
/// edited or added in the game folder since the build, or from a mod the
/// profile no longer uses in place.
pub(super) fn changed_in_place_file(check: &InPlaceCheck<'_>) -> Option<String>
{
    let built: BTreeSet<String> = check.manifest.base.iter().map(|entry| entry_key(&entry.path)).collect();
    let mut kept = BTreeSet::new();
    for destination in check.in_place
    {
        let Ok(relative) = destination.strip_prefix(check.game_root) else {
            continue;
        };
        let key = base_relative_key(relative);
        let copied = check.environment.join(relative);
        let environment_hash = sha256_file(&copied).ok();
        let is_same = built.contains(&key) && environment_hash.is_some() && environment_hash == sha256_file(destination).ok();
        if !is_same
        {
            return Some(format!("{} changed in the game folder since the build", relative.display()));
        }
        kept.insert(key);
    }
    let dropped = check
        .manifest
        .base
        .iter()
        .find(|entry| is_skipping_base_modloader(Path::new(&entry.path), check.loader_folders) && !kept.contains(&entry_key(&entry.path)));
    return dropped.map(|entry| format!("{} is from a mod the profile no longer uses in place", entry.path));
}
