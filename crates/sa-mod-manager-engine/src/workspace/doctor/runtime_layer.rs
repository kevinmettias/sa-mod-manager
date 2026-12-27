//! Runtime-layer files the active profile expects, and which imported mods provide them.

use super::{Path, Finding, FindingDraft, read_active_profile, collect_bootstrap_plan, Severity, EVIDENCE_LIMIT, BTreeSet, fs, state_directory, read_mod_config_json, collect_files_recursive, PROVIDER_SAMPLE_LIMIT, is_runtime_layer_file, read_profile_json};

/// Runtime-layer files the active profile expects but the game folder does not
/// have. A run never copies these, so the finding names the file and provider
/// and points at the reversible install command.
pub(super) fn collect_runtime_layer_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let profile = read_active_profile(game_root);
    let Ok(plan) = collect_bootstrap_plan(game_root, &profile) else
    {
        return;
    };
    // Do not repeat a file another finding already names (an adapter's
    // "ScriptHookV.dll is missing" is the same fact). Report only files no
    // existing finding covers, and those of one mod together: they are
    // installed together. Of two mods with the same file the first is named.
    let mut told: BTreeSet<String> = BTreeSet::new();
    let mut by_mod: Vec<(String, Vec<String>)> = Vec::new();
    for file in plan.files.iter().filter(|file| {
        !file.exists && !runtime_root.join(&file.destination).exists()
    })
    {
        let name = file
            .destination
            .rsplit('/')
            .next()
            .unwrap_or(&file.destination)
            .to_ascii_lowercase();
        let covering = findings.iter_mut().find(|finding| {
            finding.title.to_ascii_lowercase().contains(&name)
                || finding.detail.to_ascii_lowercase().contains(&name)
                || finding
                    .evidence
                    .iter()
                    .any(|evidence| evidence.to_ascii_lowercase().contains(&name))
        });
        if let Some(finding) = covering
        {
            // It names the file; this says where the file can come from.
            if file.installable && finding.severity != Severity::Info && finding.install_from.is_none()
            {
                finding.install_from = Some(file.mod_id.clone());
            }
            continue;
        }
        if !told.insert(file.destination.to_lowercase())
        {
            continue;
        }
        match by_mod.iter_mut().find(|(mod_id, _)| return *mod_id == file.mod_id)
        {
            Some((_, files)) => files.push(file.destination.clone()),
            None => by_mod.push((file.mod_id.clone(), vec![file.destination.clone()])),
        }
    }
    for (mod_id, files) in by_mod
    {
        let (title, them) = match files.as_slice()
        {
            [only] => (format!("{only} is not in the game folder"), "it"),
            several => (format!("{} files of {mod_id} are not in the game folder", several.len()), "them"),
        };
        FindingDraft::new("runtime", "runtime-layer-missing", Severity::Warning, &title)
            .detail(format!(
                "The profile needs {them}. Windows loads such files before the game starts, so a run does not copy them: they are installed once."
            ))
            .evidence(files.iter().take(EVIDENCE_LIMIT).map(|file| return format!("{file} from {mod_id}")).collect())
            .fix(format!("`bootstrap-install {mod_id}` puts {them} into the game folder, and `bootstrap-uninstall {mod_id}` takes {them} out again."))
            .install_from(Some(mod_id))
            .push(findings);
    }
}

/// Imported mods whose source contains one of the named bootstrap files. A
/// loader that exists in the library but not in the game needs enabling, not
/// another download.
pub(super) fn library_bootstrap_providers(game_root: &Path, names: &[&str]) -> Vec<(String, String)>
{
    let wanted: BTreeSet<String> = names
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    let mut providers = Vec::new();
    let Ok(mods) = fs::read_dir(state_directory(game_root).join("mods")) else {
        return providers;
    };
    for entry in mods.filter_map(|entry| entry.ok())
    {
        let Ok(config) = read_mod_config_json(&entry.path().join("mod.json")) else {
            continue;
        };
        let source = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        let files = if source.is_file() {
            vec![source]
        } else if source.is_dir() {
            collect_files_recursive(&source).unwrap_or_default()
        } else {
            Vec::new()
        };
        for file in files
        {
            let name = file
                .file_name()
                .map(|name| name.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if wanted.contains(&name)
            {
                providers.push((config.id.clone(), name));
                break;
            }
        }
    }
    providers.sort();
    providers.dedup();
    return providers;
}

/// How to install a file an imported mod provides: a runtime-layer file (a
/// proxy loader) is never copied by a run, so it needs `bootstrap-install`;
/// ordinary content comes with a run once its mod is on in the active profile.
pub(super) fn provider_hint(game_root: &Path, providers: &[(String, String)]) -> String
{
    let enabled = enabled_mod_ids_for_active_profile(game_root);
    let listing = |items: &[&(String, String)]| -> String {
        items
            .iter()
            .map(|(id, file)| format!("`{file}` is in imported mod `{id}`"))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let mut runtime: Vec<&(String, String)> = Vec::new();
    let mut enabled_content: Vec<&(String, String)> = Vec::new();
    let mut disabled_content: Vec<&(String, String)> = Vec::new();
    for provider in providers.iter().take(PROVIDER_SAMPLE_LIMIT)
    {
        if is_runtime_layer_file(Path::new(&provider.1))
        {
            runtime.push(provider);
        }
        else if enabled.contains(&provider.0.to_ascii_lowercase())
        {
            enabled_content.push(provider);
        }
        else
        {
            disabled_content.push(provider);
        }
    }
    let mut hints = Vec::new();
    if !enabled_content.is_empty()
    {
        hints.push(format!(
            "{}, which is on in this profile",
            listing(&enabled_content)
        ));
    }
    if !disabled_content.is_empty()
    {
        hints.push(format!(
            "{}; turn that mod on in the profile",
            listing(&disabled_content)
        ));
    }
    if let Some((first_mod, _)) = runtime.first()
    {
        hints.push(format!(
            "{}; `bootstrap-install {first_mod}` puts it into the game folder, because a run does not copy it",
            listing(&runtime)
        ));
    }
    return format!("{}.", hints.join(". "));
}

/// The enabled mod ids of the active profile, lowercased for comparison.
pub(super) fn enabled_mod_ids_for_active_profile(game_root: &Path) -> BTreeSet<String>
{
    let profile = read_active_profile(game_root);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile}.json"));
    let Ok(profile) = read_profile_json(&path) else
    {
        return BTreeSet::new();
    };
    return profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .map(|entry| entry.id.to_ascii_lowercase())
        .collect();
}
