use crate::prelude::*;

/// Adopt confidence by evidence strength, strongest first.
const CONFIDENCE_EXACT_ID: f32 = 0.9;
const CONFIDENCE_MANAGER_TARGET: f32 = 0.95;
const CONFIDENCE_NAME_MATCH: f32 = 0.6;
/// Adopted entries follow existing profile entries at ModLoader priority 100.
const BASE_LOAD_ORDER: i32 = 100;
/// A clashing profile name is first suffixed with this number.
const FIRST_SUFFIX: usize = 2;


/// One installed `modloader/<folder>` the manager can describe without copying.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct AdoptCandidate
{
    pub(crate) folder: String,
    pub(crate) path: String,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    pub(crate) matched_mod: Option<String>,
    pub(crate) confidence: f32,
    pub(crate) evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DirectChange
{
    pub(crate) path: String,
    pub(crate) bytes: u64,
    pub(crate) mtime_unix: u64,
}

/// A read-only description of the installed game state. `adopt` never copies or
/// mutates anything; it is the inverse of materialization for review.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct AdoptReport
{
    pub(crate) version: u32,
    pub(crate) game_root: String,
    pub(crate) profile: String,
    pub(crate) candidates: Vec<AdoptCandidate>,
    pub(crate) bootstrap: Vec<String>,
    pub(crate) root_asis: Vec<String>,
    pub(crate) cleo_files: usize,
    pub(crate) direct_changes: Vec<DirectChange>,
    pub(crate) warnings: Vec<String>,
}

pub(crate) fn collect_adopt_report(game_root: &Path) -> Result<AdoptReport, AppError>
{
pub(crate)     use crate::game::AdoptStyle;
    if !game_root.is_dir()
    {
        return Err(AppError::Usage(format!(
            "game folder does not exist: {}",
            game_root.display()
        )));
    }
    if let Some(install) = discover_install_at(game_root)
    {
        match install.adapter.adopt_style()
        {
            AdoptStyle::Loose(folders) =>
            {
                return Ok(collect_loose_adopt(game_root, &install, folders));
            }
            AdoptStyle::SaintsRow => return Ok(collect_saints_row_adopt(game_root, &install)),
            AdoptStyle::ModLoader => {}
        }
    }
    let profile = read_active_profile(game_root);
    let known_folders = manager_mod_folders(game_root);
    let known_ids = manager_mod_ids(game_root);
    let mut candidates = modloader_candidates(game_root, &known_folders, &known_ids)?;
    candidates.sort_by(|left, right| left.folder.cmp(&right.folder));
    let inventory = bootstrap_and_root_asis(game_root);
    let bootstrap = inventory.bootstrap;
    let root_asis = inventory.root_asis;
    let cleo_files = count_files(&game_root.join("CLEO"));
    let direct_changes = direct_changes(game_root);
    let mut warnings = Vec::new();
    if !game_root.join("modloader").is_dir()
    {
        warnings.push("No modloader/ folder found; nothing to adopt there.".to_string());
    }
    if candidates.iter().any(|candidate| candidate.matched_mod.is_none())
    {
        warnings.push(
            "Some modloader folders do not match a manager mod; they are listed as local/unmatched."
                .to_string(),
        );
    }
    if !direct_changes.is_empty()
    {
        warnings.push(
            "Direct game-file changes are listed but not attributed; review before adopting."
                .to_string(),
        );
    }
    return Ok(AdoptReport {
        version: 1,
        game_root: game_root.display().to_string(),
        profile,
        candidates,
        bootstrap,
        root_asis,
        cleo_files,
        direct_changes,
        warnings,
    });
}

fn collect_loose_adopt(
    game_root: &Path,
    install: &GameInstall,
    folders: &[&str],
) -> AdoptReport
{
    let mut candidates = Vec::new();
    for relative in folders
    {
        let root = game_root.join(relative);
        let files = collect_files_recursive(&root).unwrap_or_default();
        if files.is_empty()
        {
            continue;
        }
        let bytes = files
            .iter()
            .filter_map(|file| fs::metadata(file).ok())
            .map(|metadata| metadata.len())
            .sum();
        candidates.push(AdoptCandidate {
            folder: relative.to_string(),
            path: root.display().to_string(),
            files: files.len(),
            bytes,
            matched_mod: None,
            confidence: 0.0,
            evidence: vec![format!("{relative}/ tree")],
        });
    }
    let mut bootstrap = Vec::new();
    let bootstrap_items = install.adapter.adopt_bootstrap_items();
    for (label, relative) in bootstrap_items
    {
        if game_root.join(relative).exists()
        {
            bootstrap.push(format!("{label}: {relative}"));
        }
    }
    let mut root_asis = Vec::new();
    if let Ok(entries) = fs::read_dir(game_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.to_ascii_lowercase().ends_with(".asi")
            {
                root_asis.push(name);
            }
        }
    }
    root_asis.sort();
    return AdoptReport {
        version: 1,
        game_root: game_root.display().to_string(),
        profile: read_active_profile(game_root),
        candidates,
        bootstrap,
        root_asis,
        cleo_files: 0,
        direct_changes: Vec::new(),
        warnings: vec![
            format!("adapter: {}", install.adapter.as_str()),
            format!("variants: {}", install.variants.len()),
            "Adopted folders are referenced in place; nothing is copied.".to_string(),
            "update/ content (RPFs, DLC packs) is not adopted; apply archive edits with OpenIV."
                .to_string(),
        ],
    };
}

fn collect_saints_row_adopt(game_root: &Path, install: &GameInstall) -> AdoptReport
{
    let mut candidates = Vec::new();
    let known_ids = manager_mod_ids(game_root);
    let mods_root = ["Mods", "mods"]
        .iter()
        .map(|name| game_root.join(name))
        .find(|path| path.is_dir());
    let prefix = mods_root
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "Mods".to_string());
    let mut juiced_core: Vec<String> = Vec::new();
    if let Some(mods_root) = mods_root
        && let Ok(entries) = fs::read_dir(&mods_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            if !path.is_dir()
            {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let files = collect_files_recursive(&path).unwrap_or_default();
            if files.is_empty()
            {
                continue;
            }
            // "JUICED - ..." folders are the patch's own core content, not user
            // mods.
            if install.adapter.is_runtime_patch_folder(&name)
            {
                juiced_core.push(format!("{prefix}/{name}"));
                continue;
            }
            let bytes = files
                .iter()
                .filter_map(|file| fs::metadata(file).ok())
                .map(|metadata| metadata.len())
                .sum();
            let matched = matched_manager_mod(&name, &known_ids);
            candidates.push(AdoptCandidate {
                folder: format!("{prefix}/{name}"),
                path: path.display().to_string(),
                files: files.len(),
                bytes,
                matched_mod: matched.clone(),
                confidence: if matched.is_some() { CONFIDENCE_EXACT_ID } else { 0.0 },
                evidence: vec![format!("{prefix}/{name}/ tree")],
            });
        }
    }
    candidates.sort_by(|left, right| left.folder.cmp(&right.folder));
    let mut bootstrap = Vec::new();
    let bootstrap_items = install.adapter.adopt_bootstrap_items();
    for (label, relative) in bootstrap_items
    {
        if game_root.join(relative).exists()
        {
            bootstrap.push(format!("{label}: {relative}"));
        }
    }
    for folder in &juiced_core
    {
        bootstrap.push(format!("Juiced core mod: {folder}"));
    }
    let mut warnings = vec![
        format!("adapter: {}", install.adapter.as_str()),
        "Adopted mod folders are referenced in place; nothing is copied.".to_string(),
        "Loose root files and .vpp_pc archive edits are not adopted; use the game's own tools."
            .to_string(),
    ];
    if candidates.is_empty() && !juiced_core.is_empty()
    {
        warnings.push(
            "Only Juiced core content was found under Mods/; there is nothing to adopt."
                .to_string(),
        );
    }
    return AdoptReport {
        version: 1,
        game_root: game_root.display().to_string(),
        profile: read_active_profile(game_root),
        candidates,
        bootstrap,
        root_asis: Vec::new(),
        cleo_files: 0,
        direct_changes: Vec::new(),
        warnings,
    };
}

/// Saints Row mods live as folders under the game-root `Mods/` directory (loaded
/// by Juiced on SR2). Each subfolder becomes one identity root.
/// Juiced ships its own content as `JUICED - <name>` folders under `Mods/`.
/// These are patch data, not user mods; match the exact patch naming so a user
/// mod like "JuicedFix" stays a mod.
/// Match a `Mods/` folder to an already-imported manager mod by safe-id
/// equality; a matched folder reuses that mod's config instead of creating a
/// duplicate local package.
fn matched_manager_mod(name: &str, known: &BTreeMap<String, String>) -> Option<String>
{
    return known.get(&safe_name(name)).cloned();
}

fn manager_mod_folders(game_root: &Path) -> BTreeMap<String, (String, String)>
{
    let mut folders = BTreeMap::new();
    let mods_root = state_directory(game_root).join("mods");
    let Ok(entries) = fs::read_dir(&mods_root) else {
        return folders;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let config_path = entry.path().join("mod.json");
        let Ok(config) = read_mod_config_json(&config_path) else {
            continue;
        };
        for root in &config.install_roots
        {
            if !root.target.starts_with("modloader/")
            {
                continue;
            }
            let Some(folder) = root.target.split('/').nth(1) else {
                continue;
            };
            if folder.is_empty() || folder.starts_with('.')
            {
                continue;
            }
            folders
                .entry(folder.to_ascii_lowercase())
                .or_insert_with(|| (config.id.clone(), root.target.clone()));
        }
    }
    return folders;
}

fn modloader_candidates(
    game_root: &Path,
    known_folders: &BTreeMap<String, (String, String)>,
    known_ids: &BTreeMap<String, String>,
) -> Result<Vec<AdoptCandidate>, AppError>
{
    let root = game_root.join("modloader");
    let entries = fs::read_dir(&root)
        .with_context(|| format!("read {}", root.display()))?;
    let mut candidates = Vec::new();
    for entry in entries
    {
        let entry = entry?;
        let folder = entry.file_name().to_string_lossy().to_string();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !entry.file_type()?.is_dir() || folder.starts_with('.') || folder == "_ESSENTIALS"
        {
            continue;
        }
        let path = entry.path();
        let files = collect_files_recursive(&path)?;
        let bytes = files
            .iter()
            .filter_map(|file| fs::metadata(file).ok())
            .map(|metadata| metadata.len())
            .sum();
        let (matched_mod, confidence, evidence) = match known_folders.get(&folder.to_ascii_lowercase())
        {
            Some((mod_id, target)) => (
                Some(mod_id.clone()),
                CONFIDENCE_MANAGER_TARGET,
                vec![format!("manager target: {target}")],
            ),
            None => (None, 0.0, vec!["no manager mod target matched".to_string()]),
        };
        candidates.push(AdoptCandidate {
            folder,
            path: path.display().to_string(),
            files: files.len(),
            bytes,
            matched_mod,
            confidence,
            evidence,
        });
    }
    // A name alone is weak evidence. A matched mod is wired to the folder it
    // matched (an identity root), so a name may claim a mod only when no
    // folder is that mod's own target and no other folder's name claims it.
    let claimed: BTreeSet<String> = candidates
        .iter()
        .filter_map(|candidate| candidate.matched_mod.as_ref())
        .map(|mod_id| mod_id.to_ascii_lowercase())
        .collect();
    let named: Vec<Option<String>> = candidates
        .iter()
        .map(|candidate| match candidate.matched_mod
        {
            Some(_) => None,
            None => loose_name_match(&candidate.folder, known_folders, known_ids),
        })
        .collect();
    let mut claims_by_name: BTreeMap<String, usize> = BTreeMap::new();
    for mod_id in named.iter().flatten()
    {
        *claims_by_name.entry(mod_id.to_ascii_lowercase()).or_default() += 1;
    }
    for (candidate, mod_id) in candidates.iter_mut().zip(named)
    {
        let Some(mod_id) = mod_id else {
            continue;
        };
        let key = mod_id.to_ascii_lowercase();
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if claimed.contains(&key) || claims_by_name.get(&key).copied().unwrap_or(0) > 1
        {
            candidate.evidence = vec![format!(
                "folder name resembles manager mod `{mod_id}`, which another folder already \
                 claims; adopted as its own package"
            )];
            continue;
        }
        candidate.matched_mod = Some(mod_id.clone());
        candidate.confidence = CONFIDENCE_NAME_MATCH;
        candidate.evidence = vec![format!("folder name matched manager mod id: {mod_id}")];
    }
    return Ok(candidates);
}

fn manager_mod_ids(game_root: &Path) -> BTreeMap<String, String>
{
    let mut ids = BTreeMap::new();
    let mods_root = state_directory(game_root).join("mods");
    let Ok(entries) = fs::read_dir(&mods_root) else {
        return ids;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let config_path = entry.path().join("mod.json");
        if let Ok(config) = read_mod_config_json(&config_path)
        {
            ids.insert(safe_name(&config.id), config.id);
        }
    }
    return ids;
}

/// The one manager mod a folder's name points at, if exactly one: an equal
/// normalized name, or a name that extends the other at a separator
/// (`skygfx` and `skygfx_3_0`, never `car` and `cartoon_shader`).
fn loose_name_match(
    folder: &str,
    known_folders: &BTreeMap<String, (String, String)>,
    known_ids: &BTreeMap<String, String>,
) -> Option<String>
{
    let normalized = safe_name(folder);
    let by_folder: BTreeSet<&String> = known_folders
        .iter()
        .filter(|(known, (mod_id, _))| {
            safe_name(known) == normalized || safe_name(mod_id) == normalized
        })
        .map(|(_, (mod_id, _))| mod_id)
        .collect();
    if !by_folder.is_empty()
    {
        return single_choice(by_folder.into_iter().cloned().collect());
    }
    if let Some(mod_id) = known_ids.get(&normalized)
    {
        return Some(mod_id.clone());
    }
    return single_choice(
        known_ids
            .iter()
            .filter(|(known_id, _)| {
                has_extended_name(known_id, &normalized) || has_extended_name(&normalized, known_id)
            })
            .map(|(_, mod_id)| mod_id.clone())
            .collect(),
    );
}

fn single_choice(mut matches: Vec<String>) -> Option<String>
{
    if matches.len() != 1
    {
        return None;
    }
    return matches.pop();
}

/// Whether `name` is `prefix` followed by a separator and more.
fn has_extended_name(name: &str, prefix: &str) -> bool
{
    return name
        .strip_prefix(prefix)
        .is_some_and(|rest| rest.len() > 1 && rest.starts_with(['_', '-', '.']));
}

struct BootstrapInventory
{
    bootstrap: Vec<String>,
    root_asis: Vec<String>,
}

const BOOTSTRAP_ASIS: [&str; 4] = [
    "cleo.asi",
    "modloader.asi",
    "_nodep.asi",
    "crashinfo.sa.asi",
];
fn bootstrap_and_root_asis(game_root: &Path) -> BootstrapInventory
{
    let mut bootstrap = Vec::new();
    for item in inspect_infrastructure(game_root)
        .into_iter()
        .filter(|item| item.present)
    {
        bootstrap.push(format!("{} ({})", item.label, item.relative));
    }
    if game_root.join("modloader").join("_ESSENTIALS").is_dir()
    {
        bootstrap.push("modloader/_ESSENTIALS".to_string());
    }
    let mut root_asis = Vec::new();
    if let Ok(entries) = fs::read_dir(game_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".asi") && !BOOTSTRAP_ASIS.contains(&lower.as_str())
            {
                root_asis.push(name);
            }
        }
    }
    root_asis.sort();
    return BootstrapInventory { bootstrap, root_asis };
}

fn count_files(root: &Path) -> usize
{
    return collect_files_recursive(root)
        .map(|files| files.len())
        .unwrap_or(0);
}

const DIRECT_PATHS: [&str; 7] = [
    "models/player.img",
    "models/gta3.img",
    "models/gta_int.img",
    "anim/ped.ifp",
    "text/american.gxt",
    "data/clothes.dat",
    "data/shopping.dat",
];
fn direct_changes(game_root: &Path) -> Vec<DirectChange>
{
    let mut changes = Vec::new();
    for relative in DIRECT_PATHS
    {
        let path = game_root.join(relative);
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if !metadata.is_file()
        {
            continue;
        }
        changes.push(DirectChange {
            path: relative.to_string(),
            bytes: metadata.len(),
            mtime_unix: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0),
        });
    }
    return changes;
}

/// Result of turning the installed ModLoader state into a draft profile.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct AdoptApply
{
    pub(crate) profile: String,
    pub(crate) matched: usize,
    pub(crate) local: usize,
    pub(crate) skipped_bootstrap: usize,
    pub(crate) skipped_direct: usize,
    /// Folders already represented in the profile (merge runs only).
    pub(crate) skipped_existing: usize,
    /// Profile entries whose roots were retargeted to their live ModLoader
    /// folder (a per-profile identity root).
    pub(crate) identity_roots: usize,
}

fn adopt_existing_matched(request: AdoptMatchRequest<'_>) -> Result<Option<()>, AppError>
{
    let path = request.state.join("mods").join(request.id).join("mod.json");
    let live_folder_value = live_folder(request.candidate, request.roots);
    let overrides = identity_root_overrides(&path, &live_folder_value)?;
    if overrides.is_empty()
    {
        return Ok(None);
    }
    if try_apply_identity_overrides(request.entries, request.id, &overrides)
    {
        return Ok(Some(()));
    }
    return Ok(None);
}

/// Give an already-matched profile entry an identity-root override, when its
/// recorded roots do not already own the live folder. `None` means nothing was
/// adopted (no override applies, or the entry already had it).
struct AdoptMatchRequest<'a>
{
    state: &'a Path,
    candidate: &'a AdoptCandidate,
    id: &'a str,
    roots: AdoptRoots,
    entries: &'a mut [ProfileModEntry],
}

/// Per-profile root overrides that make a matched mod's payload live in the
/// game-relative folder it was matched to (`wanted`, from `live_folder`), when
/// none of its roots targets that folder. Empty when the mod already owns it or
/// has no enabled roots.
fn identity_root_overrides(
    config_path: &Path,
    wanted: &str,
) -> Result<BTreeMap<String, String>, AppError>
{
    let config = read_mod_config_json(config_path)?;
    let wanted = wanted.to_string();
    let roots: Vec<&ModInstallRootJson> = config
        .install_roots
        .iter()
        .filter(|root| root.enabled)
        .collect();
    if roots.is_empty()
    {
        return Ok(BTreeMap::new());
    }
    if roots
        .iter()
        .any(|root| normalize_path(&root.target).eq_ignore_ascii_case(&wanted))
    {
        return Ok(BTreeMap::new());
    }
    let mut overrides = BTreeMap::new();
    for root in roots
    {
        overrides.insert(root.source.clone(), wanted.clone());
    }
    return Ok(overrides);
}

/// Apply identity-root overrides to an existing profile entry; returns whether
/// anything changed (an already-overridden entry is an idempotent skip).
fn try_apply_identity_overrides(
    entries: &mut [ProfileModEntry],
    id: &str,
    overrides: &BTreeMap<String, String>,
) -> bool
{
    let Some(entry) = entries
        .iter_mut()
        .find(|entry| entry.id.eq_ignore_ascii_case(id))
    else {
        return false;
    };
    let mut changed = false;
    for (source, target) in overrides
    {
        let root_override = entry.root_overrides.entry(source.clone()).or_default();
        if root_override.target.as_deref() != Some(target.as_str())
        {
            root_override.target = Some(target.clone());
            changed = true;
        }
    }
    return changed;
}

/// Local packages already created for an adopted folder, keyed by folder name.
fn local_package_configs(game_root: &Path) -> BTreeMap<String, PathBuf>
{
    let state = state_directory(game_root);
    let mut map = BTreeMap::new();
    let Ok(entries) = fs::read_dir(state.join("local-packages")) else {
        return map;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let Ok(text) = read_capped(
            &entry.path().join("manifest.json"),
            MAX_CONTROL_FILE_BYTES,
        ) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let folder = value.get("folder").and_then(serde_json::Value::as_str);
        let id = value.get("id").and_then(serde_json::Value::as_str);
        if let (Some(folder), Some(id)) = (folder, id)
        {
            map.insert(
                folder.to_string(),
                state.join("mods").join(id).join("mod.json"),
            );
        }
    }
    return map;
}

/// Whether adoption adds to an existing profile or refuses to reuse it.
#[derive(Clone, Copy)]
pub(crate) enum ProfileMerge
{
    Merge,
    RefuseExisting,
}

impl ProfileMerge
{
    fn is_merging(self) -> bool
    {
        return matches!(self, ProfileMerge::Merge);
    }
}

/// Create a profile that mirrors the installed `modloader/` folders without
/// copying files. Matched manager mods are referenced; unmatched folders get a
/// local-package manifest whose `source_root` is the live game folder, so a run
/// is a no-op copy (and disabling the entry never deletes game files).
pub(crate) fn apply_adopt(
    game_root: &Path,
    profile_name: &str,
    activate: Activation,
    merge: ProfileMerge,
) -> Result<AdoptApply, AppError>
{
    // A run's files in the game folder are not the user's installed mods.
    super::baseline::ensure_no_mods_in_place(game_root, "adopting the game folder's mods")?;
    let activate = activate.is_active();
    let merge = merge.is_merging();
    let report = collect_adopt_report(game_root)?;
    if report.candidates.is_empty()
    {
        return Err(AppError::Usage(
            "nothing to adopt: no managed mod folders found".to_string(),
        ));
    }
    let profile_name = safe_name(profile_name);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let existing_profile = if profile_path.exists()
    {
        if !merge
        {
            return Err(AppError::Usage(format!(
                "profile `{profile_name}` already exists; pass --merge to add missing folders to it"
            )));
        }
        Some(read_profile_json(&profile_path)?)
    }
    else
    {
        None
    };
    let priorities = read_modloader_priorities(game_root);
    // A folder the user switched off in ModLoader is adopted switched off:
    // the profile mirrors what the game loads.
    let load_rules = crate::planning::read_modloader_ini(game_root).map(|ini| {
        let active = crate::planning::modloader_active_profile(&ini);
        return crate::planning::ModLoaderLoadRules::for_profile(&ini, &active);
    });
    let state = state_directory(game_root);
    let local_configs = local_package_configs(game_root);
    let identity = has_adapter_identity_roots(game_root);
    let roots = if identity
    {
        AdoptRoots::Identity
    }
    else
    {
        AdoptRoots::ModLoader
    };
    let mut entries = existing_profile
        .as_ref()
        .map(|profile| profile.mods.clone())
        .unwrap_or_default();
    let existing_ids: BTreeSet<String> = entries
        .iter()
        .map(|entry| entry.id.to_ascii_lowercase())
        .collect();
    let mut matched = 0usize;
    let mut local = 0usize;
    let mut skipped_existing = 0usize;
    let mut identity_roots = 0usize;
    let mut added_ids: BTreeSet<String> = BTreeSet::new();
    for (index, candidate) in report.candidates.iter().enumerate()
    {
        let (config_path, is_local) = if let Some(id) = &candidate.matched_mod
        {
            let path = state.join("mods").join(id).join("mod.json");
            if merge && existing_ids.contains(&id.to_ascii_lowercase())
            {
                // The live folder matches an existing profile mod, but that
                // mod's roots may not own it (they can target the game root).
                // Give this profile an identity-root override instead of a
                // silent skip; the mod's own config is never changed.
                let adopted = adopt_existing_matched(AdoptMatchRequest {
                    state: &state,
                    candidate,
                    id,
                    roots,
                    entries: &mut entries,
                })?
                .is_some();
                identity_roots += usize::from(adopted);
                skipped_existing += usize::from(!adopted);
                continue;
            }
            if path.is_file()
            {
                (path, false)
            }
            else
            {
                (create_local_package(game_root, candidate)?, true)
            }
        }
        else
        {
            // An earlier merge already created this folder's local package.
            let existing = if merge
            {
                local_configs.get(&candidate.folder).filter(|path| path.is_file())
            }
            else
            {
                None
            };
            match existing
            {
                Some(path) => (path.clone(), true),
                None => (create_local_package(game_root, candidate)?, true),
            }
        };
        let id = config_id(&config_path).unwrap_or_else(|| safe_name(&candidate.folder));
        // A mod whose roots own several live folders matches each of them; the
        // profile holds it once.
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if (merge && existing_ids.contains(&id.to_ascii_lowercase()))
            || !added_ids.insert(id.to_ascii_lowercase())
        {
            skipped_existing += 1;
            continue;
        }
        if is_local
        {
            local += 1;
        }
        else
        {
            matched += 1;
        }
        let load_order = priorities
            .as_ref()
            .map(|priorities| priorities.for_folder(&candidate.folder))
            .unwrap_or(BASE_LOAD_ORDER + index as i32);
        let mut root_overrides = BTreeMap::new();
        if !is_local
        {
            let live_folder_path = live_folder(candidate, roots);
            let overrides = identity_root_overrides(&config_path, &live_folder_path)?;
            for (source, target) in overrides
            {
                identity_roots += 1;
                root_overrides.insert(
                    source,
                    ProfileRootOverride {
                        enabled: None,
                        target: Some(target),
                    },
                );
            }
        }
        let skipped = load_rules
            .as_ref()
            .is_some_and(|rules| !roots.is_identity() && rules.skips(&candidate.folder));
        entries.push(ProfileModEntry {
            id,
            enabled: !skipped,
            load_order,
            config: config_path,
            root_overrides,
        });
    }
    let mut profile = existing_profile.unwrap_or_else(|| ProfileJson {
        name: profile_name.clone(),
        ..Default::default()
    });
    profile.mods = entries;
    profile.extra.insert(
        "adopted_from".to_string(),
        serde_json::Value::String(game_root.display().to_string()),
    );
    write_profile_json(game_root, &profile)?;
    if activate
    {
        set_active_profile(game_root, &profile_name)?;
    }
    return Ok(AdoptApply {
        profile: profile_name,
        matched,
        local,
        skipped_bootstrap: report.bootstrap.len() + report.root_asis.len(),
        skipped_direct: report.direct_changes.len(),
        skipped_existing,
        identity_roots,
    });
}

struct LocalPackageRoot
{
    target: String,
    kind: &'static str,
}

/// Whether an adapter points adopted roots at the live folders themselves.
#[derive(Clone, Copy)]
enum AdoptRoots
{
    Identity,
    ModLoader,
}

impl AdoptRoots
{
    fn is_identity(self) -> bool
    {
        return matches!(self, AdoptRoots::Identity);
    }
}

fn create_local_package(
    game_root: &Path,
    candidate: &AdoptCandidate,
) -> Result<PathBuf, AppError>
{
    let state = state_directory(game_root);
    let base = safe_name(&format!("local_{}", candidate.folder));
    let mut id = base.clone();
    let mut suffix = FIRST_SUFFIX;
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    while state.join("mods").join(&id).exists()
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || state.join("local-packages").join(&id).exists()
    {
        id = format!("{base}_{suffix}");
        suffix += 1;
    }
    let manifest_dir = state.join("local-packages").join(&id);
    fs::create_dir_all(&manifest_dir)?;
    let manifest = serde_json::json!({
        "version": 1,
        "id": id,
        "name": candidate.folder,
        "source": candidate.path,
        "folder": candidate.folder,
        "files": candidate.files,
        "bytes": candidate.bytes,
        "created_unix": unix_now(),
    });
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize local package: {err}")))?;
    write_text_atomic(&manifest_dir.join("manifest.json"), &format!("{text}\n"))?;

    let config_dir = state.join("mods").join(&id);
    fs::create_dir_all(&config_dir)?;
    let identity = has_adapter_identity_roots(game_root);
    let roots = if identity
    {
        AdoptRoots::Identity
    }
    else
    {
        AdoptRoots::ModLoader
    };
    let package_root = local_package_root(candidate, roots);
    let target = package_root.target;
    let kind = package_root.kind;
    // "modloader-folder" is an SA shape; an adopted GTA folder is a mixed tree.
    let shape = if identity { "mixed" } else { "modloader-folder" };
    let config = serde_json::json!({
        "version": 1,
        "id": id,
        "name": candidate.folder,
        "package": candidate.path,
        "source_root": candidate.path,
        "enabled": true,
        "shape": shape,
        "review": "auto",
        "install_roots": [{
            "source": ".",
            "target": target,
            "kind": kind,
            "enabled": true,
            "optional": false
        }]
    });
    let config_text = serde_json::to_string_pretty(&config)
        .map_err(|err| AppError::Tool(format!("serialize adopted mod: {err}")))?;
    let config_path = config_dir.join("mod.json");
    write_text_atomic(&config_path, &format!("{config_text}\n"))?;
    log_info!("adopted local package {} from {}", id, candidate.path);
    return Ok(config_path);
}

/// Where an adopted live folder should materialize. It is an identity root (the
/// source already is the destination), so a run skips identical files instead
/// of copying them.
fn local_package_root(candidate: &AdoptCandidate, roots: AdoptRoots) -> LocalPackageRoot
{
    let identity = roots.is_identity();
    let kind = if !identity
    {
        "modloader"
    }
    else
    {
        match candidate.folder.as_str()
        {
            "plugins" => "plugin",
            "scripts" => "scripts",
            _ => "direct_managed",
        }
    };
    return LocalPackageRoot { target: live_folder(candidate, roots), kind };
}

fn config_id(path: &Path) -> Option<String>
{
    return path
        .parent()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .map(str::to_string);
}

/// The game-relative folder an adoption candidate lives in. Identity adapters
/// list game-relative folders (`plugins`, `Mods/<name>`); SA lists the names of
/// folders under `modloader/`.
fn live_folder(candidate: &AdoptCandidate, roots: AdoptRoots) -> String
{
    let identity = roots.is_identity();
    if identity
    {
        return candidate.folder.clone();
    }
    return format!("modloader/{}", candidate.folder);
}

/// Adopted roots keep pointing at the live folder. On the identity adapters
/// that is the folder itself (`plugins/`, `scripts/`, `mods/`, `lml/`,
/// `Mods/<name>`), not a ModLoader sandbox that does not exist there.
fn has_adapter_identity_roots(game_root: &Path) -> bool
{
    return discover_install_at(game_root)
        .map(|install| install.adapter.has_adopt_identity_roots())
        .unwrap_or(false);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the adopted profile under judgment is what these name.
    const SAMPLE_TWO: usize = 2;
    const SAMPLE_THREE: usize = 3;

    #[test]
    fn mods_folder_matches_imported_mod_by_id()
    {
        let mut known = BTreeMap::new();
        known.insert("mytexturemod".to_string(), "MyTextureMod".to_string());
        assert_eq!(
            matched_manager_mod("MyTextureMod", &known).as_deref(),
            Some("MyTextureMod")
        );
        assert!(matched_manager_mod("OtherMod", &known).is_none());
    }

    #[test]
    fn nothing_is_adopted_while_a_run_is_still_applied()
    {
        // Adopt registers what it finds in the game folder as the user's own
        // installed mods. A run not cleaned up yet has its files there too
        // (GTA IV plugins and scripts are adopted file by file), so they were
        // adopted as live mods, and the run's cleanup then deleted them from
        // under their new configs.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-applied-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(game_root.join("plugins")).fixture("create plugins");
        fs::write(game_root.join("GTAIV.exe"), b"exe").fixture("write exe");
        fs::write(game_root.join("plugins").join("Deployed.asi"), b"asi").fixture("a run's file");
        ensure_state(&game_root).fixture("state");
        let journal = state_directory(&game_root).join("journals").join("run-default-1.journal");
        fs::create_dir_all(journal.parent().fixture("journals")).fixture("create journals");
        fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
        crate::planning::record_deploy_event(&game_root, "prepared", "default", &journal).fixture("record prepare");

        let refused = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting);

        assert!(refused.is_err(), "nothing is adopted over an applied run");
        assert!(
            !state_directory(&game_root).join("profiles").join("adopted.json").exists(),
            "no profile was written"
        );
        crate::planning::record_deploy_event(&game_root, "rolled-back", "", &journal).fixture("record cleanup");
        apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting)
            .fixture("adopt once the run is cleaned up");
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }

    #[test]
    fn gta_iv_adopt_targets_live_folders_without_a_modloader_path()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-iv-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&game_root).fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(game_root.join("plugins")).fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("plugins").join("Mod.asi"), b"asi")
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(game_root.join("scripts")).fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("scripts").join("My.net.dll"), b"dll")
            .fixture("the test fixture is created before this assertion reads it");
        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");

        apply_adopt(&game_root, "adopted-iv", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt applies");

        let profile = read_profile_json(
            &state_directory(&game_root)
                .join("profiles")
                .join("adopted-iv.json"),
        )
        .fixture("profile was written");
        let mut targets: Vec<String> = Vec::new();
        for entry in &profile.mods
        {
            let config = read_mod_config_json(&entry.config).fixture("mod config was written");
            assert_eq!(config.shape.as_deref(), Some("mixed"));
            for root in &config.install_roots
            {
                // GTA IV has no modloader folder; adopted roots point at the
                // live plugins/, scripts/ (or update/) folders.
                assert_ne!(root.kind, "modloader");
                targets.push(root.target.clone());
            }
        }
        targets.sort();
        assert_eq!(targets, vec!["plugins".to_string(), "scripts".to_string()]);
        fs::remove_dir_all(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn adopts_modloader_folders_without_copying()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(game_root.join("modloader").join("KnownMod"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(game_root.join("modloader").join("UnknownMod"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("modloader").join("KnownMod").join("a.dff"), b"a")
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(game_root.join("modloader").join("UnknownMod").join("b.dff"), b"b")
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(game_root.join(".sa-mod-manager").join("mods").join("known"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(
            game_root
                .join(".sa-mod-manager")
                .join("mods")
                .join("known")
                .join("mod.json"),
            r#"{"id":"known","package":"known","install_roots":[{"source":".","target":"modloader/KnownMod","kind":"modloader"}]}"#,
        )
        .fixture("the test fixture is created before this assertion reads it");

        let report = collect_adopt_report(&game_root).fixture("adopt the fixture");
        let known = report
            .candidates
            .iter()
            .find(|candidate| candidate.folder == "KnownMod")
            .fixture("KnownMod is listed");
        assert_eq!(known.matched_mod.as_deref(), Some("known"));
        assert!(known.confidence > CONFIDENCE_EXACT_ID);
        let unknown = report
            .candidates
            .iter()
            .find(|candidate| candidate.folder == "UnknownMod")
            .fixture("UnknownMod is listed");
        assert!(unknown.matched_mod.is_none());
        assert!(!game_root.join("library").exists(), "adopt must not copy");
        fs::remove_dir_all(&game_root).fixture("remove the test fixture");
    }


    #[test]
    fn apply_creates_a_profile_without_copying_files()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-apply-{}-{}",
            std::process::id(),
            unix_now()
        ));
        for folder in apply_creates_a_profile_without_copying_files_cases()
        {
            fs::create_dir_all(game_root.join("modloader").join(folder))
                .fixture("create fixture");
            fs::write(
                game_root.join("modloader").join(folder).join("file.dff"),
                b"x",
            )
            .fixture("write fixture");
        }
        let known_dir = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("known");
        fs::create_dir_all(&known_dir).fixture("create fixture");
        fs::write(
            known_dir.join("mod.json"),
            r#"{"version":1,"id":"known","package":"known","install_roots":[{"source":".","target":"modloader/KnownMod","kind":"modloader"}]}"#,
        )
        .fixture("write fixture");

        let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("apply adopt");
        assert_eq!(result.matched, 1);
        assert_eq!(result.local, 1);
        let profile = read_profile_json(
            &game_root
                .join(".sa-mod-manager")
                .join("profiles")
                .join("adopted.json"),
        )
        .fixture("read adopted profile");
        assert_eq!(profile.mods.len(), SAMPLE_TWO);
        assert!(!game_root.join(".sa-mod-manager").join("library").exists());
        assert!(game_root
            .join(".sa-mod-manager")
            .join("local-packages")
            .join("local_unknownmod")
            .join("manifest.json")
            .is_file());

        // An existing profile is only reused with merge, and merge is idempotent.
        let refused = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting)
            .expect_err("existing profile is refused without merge");
        assert!(refused.to_string().contains("--merge"));

        fs::create_dir_all(game_root.join("modloader").join("LaterMod"))
            .fixture("create fixture");
        fs::write(
            game_root
                .join("modloader")
                .join("LaterMod")
                .join("file.dff"),
            b"x",
        )
        .fixture("write fixture");
        let merged = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge");
        assert_eq!(merged.skipped_existing, SAMPLE_TWO);
        assert_eq!(merged.local, 1);
        let profile = read_profile_json(
            &game_root
                .join(".sa-mod-manager")
                .join("profiles")
                .join("adopted.json"),
        )
        .fixture("read merged profile");
        assert_eq!(profile.mods.len(), SAMPLE_THREE);

        let again = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge again");
        assert_eq!(again.local, 0);
        assert_eq!(again.matched, 0);
        assert_eq!(again.skipped_existing, SAMPLE_THREE);
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }



    /// Cases for `apply_creates_a_profile_without_copying_files`, declared apart from the logic that reads them.
    fn apply_creates_a_profile_without_copying_files_cases() -> Vec<&'static str>
    {
        return vec!["KnownMod", "UnknownMod"];
    }


    #[test]
    fn a_folder_name_never_claims_another_mods_identity()
    {
        // `SkyGfx_Extra` is not the skygfx mod, and `Car` is not
        // cartoon_shader, but a bare prefix matched both: a fresh adopt wrote
        // skygfx into the profile twice, and a merge retargeted the profile's
        // skygfx at `modloader/SkyGfx_HD`, so the next run copied skygfx over
        // an unrelated mod's files.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-loose-{}-{}",
            std::process::id(),
            unix_now()
        ));
        for folder in a_folder_name_never_claims_another_mods_identity_cases()
        {
            fs::create_dir_all(game_root.join("modloader").join(folder)).fixture("create fixture");
            fs::write(game_root.join("modloader").join(folder).join("file.dff"), b"x")
                .fixture("write fixture");
        }
        for (id, target) in a_folder_name_never_claims_another_mods_identity_cases_2()
        {
            let config_dir = state_directory(&game_root).join("mods").join(id);
            fs::create_dir_all(&config_dir).fixture("create fixture");
            fs::write(
                config_dir.join("mod.json"),
                format!(
                    r#"{{"version":1,"id":"{id}","package":"{id}","install_roots":[{{"source":".","target":"{target}","kind":"modloader","enabled":true,"optional":false}}]}}"#
                ),
            )
            .fixture("write fixture");
        }
        let profile_path = state_directory(&game_root).join("profiles").join("adopted.json");

        let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

        assert_eq!(result.matched, 1);
        assert_eq!(result.local, SAMPLE_TWO);
        let profile = read_profile_json(&profile_path).fixture("read profile");
        let mut ids: Vec<&str> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, vec!["local_car", "local_skygfx_extra", "skygfx"]);

        fs::create_dir_all(game_root.join("modloader").join("SkyGfx_HD")).fixture("create fixture");
        fs::write(game_root.join("modloader").join("SkyGfx_HD").join("file.dff"), b"x")
            .fixture("write fixture");
        let merged = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge");

        assert_eq!(merged.local, 1);
        let profile = read_profile_json(&profile_path).fixture("read profile");
        let skygfx = profile
            .mods
            .iter()
            .find(|entry| entry.id == "skygfx")
            .fixture("skygfx stays in the profile");
        assert!(skygfx.root_overrides.is_empty(), "{:?}", skygfx.root_overrides);
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }



    /// Cases for `a_folder_name_never_claims_another_mods_identity`, declared apart from the logic that reads them.
    fn a_folder_name_never_claims_another_mods_identity_cases() -> Vec<&'static str>
    {
        return vec!["SkyGfx", "SkyGfx_Extra", "Car"];
    }

    /// Cases for `a_folder_name_never_claims_another_mods_identity`, declared apart from the logic that reads them.
    fn a_folder_name_never_claims_another_mods_identity_cases_2() -> Vec<(&'static str, &'static str)>
    {
        return vec![("skygfx", "modloader/SkyGfx"), ("cartoon_shader", ".")];
    }

    #[test]
    fn a_mod_owning_two_live_folders_is_adopted_once()
    {
        // Both folders are the pack's own targets, so each matched it, and the
        // profile received the pack twice: one run deployed it twice over and
        // enabling or disabling it reached only the first entry.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-two-folders-{}-{}",
            std::process::id(),
            unix_now()
        ));
        for folder in a_mod_owning_two_live_folders_is_adopted_once_cases()
        {
            fs::create_dir_all(game_root.join("modloader").join(folder)).fixture("create fixture");
            fs::write(game_root.join("modloader").join(folder).join("file.dff"), b"x")
                .fixture("write fixture");
        }
        let config_dir = state_directory(&game_root).join("mods").join("pack");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        fs::write(
            config_dir.join("mod.json"),
            r#"{"version":1,"id":"pack","package":"pack","install_roots":[{"source":"cars","target":"modloader/PackCars","kind":"modloader","enabled":true,"optional":false},{"source":"skins","target":"modloader/PackSkins","kind":"modloader","enabled":true,"optional":false}]}"#,
        )
        .fixture("write fixture");

        apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

        let profile = read_profile_json(
            &state_directory(&game_root).join("profiles").join("adopted.json"),
        )
        .fixture("read profile");
        let ids: Vec<&str> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["pack"]);
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }


    /// Cases for `a_mod_owning_two_live_folders_is_adopted_once`, declared apart from the logic that reads them.
    fn a_mod_owning_two_live_folders_is_adopted_once_cases() -> Vec<&'static str>
    {
        return vec!["PackCars", "PackSkins"];
    }
    #[test]
    fn a_matched_saints_row_mod_is_pointed_at_its_live_mods_folder()
    {
        // A Saints Row candidate is `Mods/<name>`, already game-relative. The
        // identity override prefixed it with `modloader/`, so the matched mod
        // was retargeted into `modloader/Mods/MyMod`, a folder no Saints Row
        // game reads, and the next run copied the mod there.
        let game_root = saints_row_fixture("sr2-matched", "SR2_pc.exe");
        let config_dir = state_directory(&game_root).join("mods").join("mymod");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        fs::write(
            config_dir.join("mod.json"),
            r#"{"version":1,"id":"mymod","package":"mymod","install_roots":[{"source":"payload","target":".","kind":"direct_managed","enabled":true,"optional":false}]}"#,
        )
        .fixture("write fixture");

        let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

        assert_eq!(result.matched, 1);
        let profile = read_profile_json(
            &state_directory(&game_root).join("profiles").join("adopted.json"),
        )
        .fixture("read profile");
        let entry = profile
            .mods
            .iter()
            .find(|entry| entry.id == "mymod")
            .fixture("the matched mod is in the profile");
        assert_eq!(
            entry
                .root_overrides
                .get("payload")
                .and_then(|root_override| root_override.target.as_deref()),
            Some("Mods/MyMod")
        );
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }


    #[test]
    fn an_adopted_saints_row_the_third_folder_stays_where_it_lies()
    {
        // SR3 and Remastered adopt the same `Mods/<name>` folders as SR2, but
        // only SR2 counted as an identity adapter, so their local packages
        // targeted `modloader/Mods/<name>` and a run copied the live folder
        // into a tree the game never reads instead of leaving it in place.
        for (label, executable) in an_adopted_saints_row_the_third_folder_stays_where_it_lies_cases()
        {
            let game_root = saints_row_fixture(label, executable);

            let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("adopt");

            assert_eq!(result.local, 1, "{executable}");
            let profile = read_profile_json(
                &state_directory(&game_root).join("profiles").join("adopted.json"),
            )
            .fixture("read profile");
            let config =
                read_mod_config_json(&profile.mods[0].config).fixture("read local package");
            assert_eq!(config.install_roots[0].target, "Mods/MyMod", "{executable}");
            assert_ne!(config.install_roots[0].kind, "modloader", "{executable}");
            fs::remove_dir_all(&game_root).fixture("remove fixture");
        }
    }


    /// Cases for `an_adopted_saints_row_the_third_folder_stays_where_it_lies`, declared apart from the logic that reads them.
    fn an_adopted_saints_row_the_third_folder_stays_where_it_lies_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("sr3", "SaintsRowTheThird.exe"), ("sr3r", "SRTTR.exe")];
    }
    #[test]
    fn a_matched_live_folder_becomes_a_profile_identity_root()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-identity-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let live = game_root.join("modloader").join("Weapons Pack");
        fs::create_dir_all(&live).fixture("create fixture");
        fs::write(live.join("file.dff"), b"x").fixture("write fixture");
        let weapons_dir = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("weapons_pack");
        fs::create_dir_all(&weapons_dir).fixture("create fixture");
        fs::write(
            weapons_dir.join("mod.json"),
            r#"{"version":1,"id":"weapons_pack","package":"weapons_pack","install_roots":[{"source":"To the GTA root folder","target":".","kind":"direct"}]}"#,
        )
        .fixture("write fixture");

        let result = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting).fixture("apply adopt");
        assert_eq!(result.matched, 1);
        assert_eq!(result.identity_roots, 1);
        let profile = read_profile_json(
            &game_root
                .join(".sa-mod-manager")
                .join("profiles")
                .join("adopted.json"),
        )
        .fixture("read adopted profile");
        let entry = profile
            .mods
            .iter()
            .find(|entry| entry.id == "weapons_pack")
            .fixture("matched mod is in the profile");
        let root_override = entry
            .root_overrides
            .get("To the GTA root folder")
            .fixture("the root is overridden");
        assert_eq!(
            root_override.target.as_deref(),
            Some("modloader/Weapons Pack")
        );
        // The mod's own config is untouched: the override is per profile.
        let config = read_mod_config_json(&weapons_dir.join("mod.json"))
            .fixture("read mod config");
        assert_eq!(config.install_roots[0].target, ".");

        let again = apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::Merge).fixture("merge again");
        assert_eq!(again.identity_roots, 0, "re-applying is idempotent");
        assert_eq!(again.skipped_existing, 1);
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }

    fn saints_row_fixture(label: &str, executable: &str) -> PathBuf
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-{label}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(game_root.join("Mods").join("MyMod")).fixture("create fixture");
        fs::write(game_root.join(executable), b"exe").fixture("write fixture");
        fs::write(game_root.join("Mods").join("MyMod").join("x.xtbl"), b"x")
            .fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        return game_root;
    }
}
#[cfg(test)]
mod ignored_folder_tests
{
    use super::*;

    #[test]
    fn a_folder_modloader_skips_is_adopted_switched_off()
    {
        // Adopt mirrors the installed game, but entered every ModLoader folder
        // as enabled, also those the user had switched off in ModLoader: an
        // IgnoreMods entry (in the active profile or one it inherits) or a
        // priority of 0. The adopted profile then counted mods the game never
        // loaded as providers, and preflight told the user to undo ignores
        // they had set on purpose.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-adopt-ignored-{}-{}",
            std::process::id(),
            unix_now()
        ));
        for folder in ["Cars", "Old Skins", "Zeroed"]
        {
            fs::create_dir_all(game_root.join("modloader").join(folder)).fixture("create fixture");
            fs::write(game_root.join("modloader").join(folder).join("file.dff"), b"x").fixture("write fixture");
        }
        fs::write(
            game_root.join("modloader").join("modloader.ini"),
            "[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.Config]\r\nParents = Base\r\n\r\n[Profiles.Mine.Priority]\r\nZeroed = 0\r\n\r\n[Profiles.Base.IgnoreMods]\r\nold*\r\n",
        )
        .fixture("write fixture");

        apply_adopt(&game_root, "adopted", Activation::LeaveInactive, ProfileMerge::RefuseExisting)
            .fixture("apply adopt");

        let profile = read_profile_json(
            &game_root.join(".sa-mod-manager").join("profiles").join("adopted.json"),
        )
        .fixture("read adopted profile");
        let enabled = |id: &str| {
            return profile
                .mods
                .iter()
                .find(|entry| entry.id == id)
                .map(|entry| entry.enabled)
                .fixture("the folder is adopted");
        };
        assert!(enabled("local_cars"), "a folder ModLoader loads stays enabled");
        assert!(!enabled("local_old_skins"), "a folder the inherited profile ignores is off");
        assert!(!enabled("local_zeroed"), "a folder at priority 0 is off");
        fs::remove_dir_all(&game_root).fixture("remove fixture");
    }
}
