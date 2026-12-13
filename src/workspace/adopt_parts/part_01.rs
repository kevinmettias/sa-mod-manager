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
