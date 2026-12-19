//! Adoption report for Saints Row's `Mods/<name>` folders, matched to imported mods by safe id.

use super::{Path, GameAdapterId, AdoptReport, manager_mod_ids, fs, collect_files_recursive, AdoptCandidate, CONFIDENCE_EXACT_ID, read_active_profile, BTreeMap, safe_name};

/// Adopt a `Mods/<name>` tree: each subfolder becomes one identity root and
/// runtime-patch core folders go to the bootstrap item list. Used for compiled
/// Saints Row adapters and external packages declaring the `mods-tree` style.
pub(super) fn collect_mods_tree_adopt(
    game_root: &Path,
    label: &str,
    spec: Option<&crate::capabilities::package_store::AdoptSpec>,
    adapter: Option<GameAdapterId>,
) -> AdoptReport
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
            let runtime_patch = match spec
            {
                Some(spec) =>
                {
                    let lower = name.to_ascii_lowercase();
                    spec.runtime_patch_names
                        .iter()
                        .any(|known| known == &lower)
                        || spec
                            .runtime_patch_prefixes
                            .iter()
                            .any(|prefix| lower.starts_with(prefix))
                }
                None => adapter.is_some_and(|adapter| adapter.is_runtime_patch_folder(&name)),
            };
            if runtime_patch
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
    let bootstrap_items: Vec<(String, String)> = match spec
    {
        Some(spec) => spec
            .bootstrap
            .iter()
            .map(|item| (item.label.clone(), item.path.clone()))
            .collect(),
        None => adapter
            .map(|adapter| {
                adapter
                    .adopt_bootstrap_items()
                    .iter()
                    .map(|(label, path)| ((*label).to_string(), (*path).to_string()))
                    .collect()
            })
            .unwrap_or_default(),
    };
    for (label, relative) in &bootstrap_items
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
        format!("adapter: {label}"),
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
pub(super) fn matched_manager_mod(name: &str, known: &BTreeMap<String, String>) -> Option<String>
{
    return known.get(&safe_name(name)).cloned();
}
