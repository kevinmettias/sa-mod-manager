//! Whether a refreshed modloader.ini makes the environment what a fresh build would, or why it still needs a rebuild.

use crate::model::CowEntryKind;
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
    let planned = match planned_files(game_root, &plan.placements)
    {
        Ok(planned) => planned,
        Err(reason) => return Ok(RefreshCurrency::stale(reason)),
    };
    let recorded = effective_overlay(&manifest.overlay);
    if let Some(reason) = first_unbuilt_placement(&planned, &recorded)?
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
    let ignore_folders = match leftover_modloader_folders(
        &planned,
        &recorded,
        runtime_ini_key.as_deref(),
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
/// path overwrites an earlier one, as the build copies them in order.
pub(super) fn planned_files<'a>(
    game_root: &Path,
    placements: &'a [super::super::run_plan::RunPlanPlacement],
) -> Result<BTreeMap<String, PlannedFile<'a>>, String>
{
    let mut planned = BTreeMap::new();
    for placement in placements
    {
        let Ok(relative) = placement.destination.strip_prefix(game_root) else {
            return Err(format!(
                "`{}` places {} outside the game folder",
                placement.mod_id,
                placement.destination.display()
            ));
        };
        let path = relative_string(relative);
        planned.insert(entry_key(&path), PlannedFile { path, placement });
    }
    return Ok(planned);
}

/// The manifest's last entry for each path: the file the environment holds.
pub(super) fn effective_overlay(overlay: &[CowEntry]) -> BTreeMap<String, &CowEntry>
{
    return overlay.iter().map(|entry| (entry_key(&entry.path), entry)).collect();
}

/// The first placed file the environment does not hold as the build would
/// copy it now: missing, from another mod, or with other bytes.
pub(super) fn first_unbuilt_placement(
    planned: &BTreeMap<String, PlannedFile<'_>>,
    recorded: &BTreeMap<String, &CowEntry>,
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
        let source_hash = sha256_file(&file.placement.source)?;
        if entry.sha256.as_deref() != Some(source_hash.as_str())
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
) -> Result<Vec<String>, String>
{
    let used: BTreeSet<String> = planned
        .values()
        .filter_map(|file| modloader_folder_of(&file.path))
        .map(str::to_lowercase)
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
        let Some(folder) = modloader_folder_of(&entry.path).filter(|folder| !folder.starts_with('.')) else {
            let loader_label = crate::model::ContentCategory::viewer_label(
                crate::model::ContentViewerKind::LoaderFolders,
                "Loader",
            );
            return Err(format!(
                "{} from {owner} is no longer placed, and outside a {loader_label} mod folder it still loads",
                entry.path
            ));
        };
        if used.contains(&folder.to_lowercase())
        {
            return Err(format!(
                "{} from {owner} is no longer placed, and its folder {folder} holds files the profile places",
                entry.path
            ));
        }
        folders.insert(folder.to_lowercase(), folder.to_string());
    }
    return Ok(folders.into_values().collect());
}

/// The mod folder a game-relative path lies in under `modloader/`, when it
/// is a file inside one.
pub(super) fn modloader_folder_of(path: &str) -> Option<&str>
{
    let mut parts = path.split(['/', '\\']);
    let first = parts.next()?;
    let folder = parts.next()?;
    let is_inside = crate::constants::is_loader_folder_word(first)
        && !folder.is_empty()
        && parts.next().is_some();
    return is_inside.then_some(folder);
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
        .find(|entry| is_skipping_base_modloader(Path::new(&entry.path)) && !kept.contains(&entry_key(&entry.path)));
    return dropped.map(|entry| format!("{} is from a mod the profile no longer uses in place", entry.path));
}
