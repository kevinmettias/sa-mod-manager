//! Adoption report for adapters whose mods sit in fixed loose game folders (`plugins/`, `scripts/`).

use super::{Path, AdoptReport, collect_files_recursive, fs, AdoptCandidate, read_active_profile};

pub(super) fn collect_package_adopt(
    game_root: &Path,
    external: &crate::game::ExternalInstall,
    spec: Option<&crate::capabilities::package_store::AdoptSpec>,
) -> AdoptReport
{
    return collect_spec_adopt(
        game_root,
        external.game.as_str(),
        external.variants.len(),
        spec,
    );
}

pub(super) fn collect_spec_adopt(
    game_root: &Path,
    label: &str,
    variant_count: usize,
    spec: Option<&crate::capabilities::package_store::AdoptSpec>,
) -> AdoptReport
{
    let (folders, bootstrap_items, package_warnings) = match spec
    {
        Some(spec) =>
        {
            let items: Vec<(String, String)> = spec
                .bootstrap
                .iter()
                .map(|item| (item.label.clone(), item.path.clone()))
                .collect();
            (spec.folders.clone(), items, spec.warnings.clone())
        }
        None => (Vec::new(), Vec::new(), Vec::new()),
    };
    return collect_adopt_folders(
        game_root,
        &folders,
        &bootstrap_items,
        &package_warnings,
        label,
        variant_count,
    );
}

fn collect_adopt_folders(
    game_root: &Path,
    folders: &[String],
    bootstrap_items: &[(String, String)],
    package_warnings: &[String],
    label: &str,
    variant_count: usize,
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
            let lower = name.to_ascii_lowercase();
            if crate::parsing::component_rule_matches(&lower, &crate::prelude::Component::ASI)
            {
                root_asis.push(name);
            }
        }
    }
    root_asis.sort();
    let mut warnings = vec![
        format!("adapter: {label}"),
        format!("variants: {variant_count}"),
        "Adopted folders are referenced in place; nothing is copied.".to_string(),
    ];
    warnings.extend(package_warnings.iter().cloned());
    return AdoptReport {
        version: 1,
        game_root: game_root.display().to_string(),
        profile: read_active_profile(game_root),
        candidates,
        bootstrap,
        root_asis,
        cleo_files: 0,
        direct_changes: Vec::new(),
        warnings,
    };
}
