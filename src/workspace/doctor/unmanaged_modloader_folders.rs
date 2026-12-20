//! Folders under `modloader` in the game that no manager mod or permanent install accounts for.

use super::{BTreeSet, Path, Finding, fs, state_directory, read_mod_config_json, FindingDraft, Severity, read_active_profile, BTreeMap, read_profile_json, unescape_value};

pub(super) const EVIDENCE_LIMIT_LONG: usize = 10;

/// Record a mod's ModLoader target and the folder it owns.
pub(super) fn record_modloader_target(
    target: &str,
    targets: &mut Vec<String>,
    owned: &mut BTreeSet<String>,
)
{
    targets.push(target.to_string());
    let Some(folder) = target.strip_prefix("modloader/")
    else
    {
        return;
    };
    let Some(folder) = folder.split('/').next()
    else
    {
        return;
    };
    owned.insert(folder.to_ascii_lowercase());
}

/// ModLoader folders present in the game but not referenced by any manager mod.
pub(super) fn collect_unmanaged_modloader_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let Some(modloader) = crate::workspace::modloader_layout(runtime_root).map(|layout| layout.folder) else
    {
        return;
    };
    let Ok(entries) = fs::read_dir(&modloader) else {
        return;
    };
    let mut owned: BTreeSet<String> = BTreeSet::new();
    // The active profile's identity-root overrides own live folders even when
    // the mod config's own roots point elsewhere (F43's per-profile model).
    let profile_overrides = active_profile_root_overrides(game_root);
    // Imported mods by id/name with the targets their roots use. A live folder
    // that names one of them but is not owned by a `modloader/` root is a
    // different case from a folder nothing knows about.
    let mut imported: Vec<(String, String, Vec<String>)> = Vec::new();
    if let Ok(mods) = fs::read_dir(state_directory(game_root).join("mods"))
    {
        for entry in mods.filter_map(|entry| entry.ok())
        {
            let Ok(config) = read_mod_config_json(&entry.path().join("mod.json")) else {
                continue;
            };
            let overrides = profile_overrides.get(&config.id.to_ascii_lowercase());
            let mut targets = Vec::new();
            for root in &config.install_roots
            {
                let target = overrides
                    .and_then(|overrides| overrides.get(&root.source))
                    .cloned()
                    .unwrap_or_else(|| root.target.clone());
                record_modloader_target(&target, &mut targets, &mut owned);
            }
            let haystack = super::super::load_order::normalize_match_text(&format!(
                "{} {}",
                config.id,
                config.name.as_deref().unwrap_or("")
            ));
            imported.push((config.id.clone(), haystack, targets));
        }
    }
    let installed = installed_modloader_folders(game_root, &modloader);
    owned.extend(installed);
    let mut unmanaged = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('_')
        {
            continue;
        }
        if !owned.contains(&name.to_ascii_lowercase())
        {
            unmanaged.push(name);
        }
    }
    if unmanaged.is_empty()
    {
        return;
    }
    unmanaged.sort();
    let mut unmatched = Vec::new();
    for name in unmanaged
    {
        let key = super::super::load_order::normalize_match_text(&name);
        let matched = imported.iter().find(|(id, haystack, _)| {
            super::super::load_order::normalize_match_text(id) == key || haystack.contains(&key)
        });
        let Some((id, _, targets)) = matched else {
            unmatched.push(name);
            continue;
        };
        let target_list = if targets.is_empty() {
            "(none)".to_string()
        } else {
            targets.join(", ")
        };
        FindingDraft::new(
            "modloader",
            "modloader.unmanaged_matched_folder",
            Severity::Info,
            &format!("ModLoader folder `{name}` is not managed but matches imported mod `{id}`"),
        )
        .detail(format!(
            "That mod's install roots target {target_list}; `adopt --merge --apply --profile <active>` adds a per-profile identity root so this live folder is represented."
        ))
        .evidence(vec![name])
        .fix("Run `adopt --merge --apply --profile <active>` to model this live folder as a profile identity root.")
        .push(findings);
    }
    if unmatched.is_empty()
    {
        return;
    }
    let profile = read_active_profile(game_root);
    FindingDraft::new(
        "modloader",
        "modloader.unmanaged_folders",
        Severity::Info,
        &format!("{} ModLoader folder(s) are not managed", unmatched.len()),
    )
    .detail("They load normally but the manager cannot disable or reorder them.")
    .evidence(unmatched.iter().take(EVIDENCE_LIMIT_LONG).cloned().collect())
    .fix(format!(
        "Run `adopt --merge --apply --profile {profile}` to model them in this profile without copying files."
    ))
    .push(findings);
}

/// The active profile's enabled root-target overrides, keyed by lowercase mod
/// id and then by install-root source.
pub(super) fn active_profile_root_overrides(game_root: &Path) -> BTreeMap<String, BTreeMap<String, String>>
{
    let profile_name = read_active_profile(game_root);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else {
        return BTreeMap::new();
    };
    let mut overrides: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let targets: BTreeMap<String, String> = entry
            .root_overrides
            .iter()
            .filter_map(|(source, root_override)| {
                root_override
                    .target
                    .clone()
                    .map(|target| (source.clone(), target))
            })
            .collect();
        if !targets.is_empty()
        {
            overrides.insert(entry.id.to_ascii_lowercase(), targets);
        }
    }
    return overrides;
}

/// ModLoader folders (lowercased) a permanent install still in place wrote.
/// Such an install keeps no mod config, but its journal records every file it
/// wrote, and uninstalling it removes them: the manager manages the folder.
pub(super) fn installed_modloader_folders(game_root: &Path, modloader: &Path) -> BTreeSet<String>
{
    let state = state_directory(game_root);
    let prefix = format!(
        "{}/",
        modloader.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
    );
    let mut folders = BTreeSet::new();
    for txid in super::super::gc::permanent_installs_still_applied(game_root, &state)
    {
        let journal = state.join("journals").join(format!("{txid}.journal"));
        let Ok(text) = fs::read_to_string(&journal) else {
            continue;
        };
        for line in text.lines()
        {
            let Some(record) = line.strip_prefix("new=").or_else(|| line.strip_prefix("backup=")) else {
                continue;
            };
            let destination = unescape_value(record.split('|').next().unwrap_or_default())
                .replace('\\', "/")
                .to_lowercase();
            if let Some((folder, _)) = destination.strip_prefix(&prefix).and_then(|rest| rest.split_once('/'))
            {
                folders.insert(folder.to_string());
            }
        }
    }
    return folders;
}
