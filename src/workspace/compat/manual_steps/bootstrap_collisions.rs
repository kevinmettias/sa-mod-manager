//! Runtime-layer files more than one enabled mod ships, which the user installs by hand.

use super::{Serialize, Path, AppError, indexed_mods, state_directory, read_profile_json, step_choices_from_profile, path_from_package_root, collect_files_recursive, normalize_path, BTreeMap, MIN_PROVIDERS_FOR_CONFLICT, chosen_provider};

/// One runtime-layer file two enabled mods both ship (an ASI loader, proxy DLL
/// or ModLoader runtime). Runs never copy bootstrap roots, so load order cannot
/// pick between them; the user installs one provider's layer by hand.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapCollision
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    /// The provider the user installed, when one is recorded (`step-choice`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) chosen: Option<String>,
}

/// Every bootstrap file provided by more than one enabled mod, keyed
/// case-insensitively because Windows resolves both spellings to one file.
pub(crate) fn collect_bootstrap_collisions(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<BootstrapCollision>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let mut per_mod: Vec<(String, Vec<String>)> = Vec::new();
    for indexed in &mods
    {
        per_mod.push((indexed.id.clone(), indexed_bootstrap_targets(indexed)));
    }
    let mut collisions = bootstrap_collisions_from(&per_mod);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    if let Ok(profile) = read_profile_json(&profile_path)
    {
        apply_bootstrap_choices(&mut collisions, &step_choices_from_profile(&profile));
    }
    return Ok(collisions);
}

/// The bootstrap file targets one indexed mod provides.
pub(in crate::workspace::compat) fn indexed_bootstrap_targets(indexed: &crate::planning::IndexedMod) -> Vec<String>
{
    let mut targets = Vec::new();
    for root in &indexed.roots
    {
        if !root.kind.eq_ignore_ascii_case("bootstrap")
        {
            continue;
        }
        let Ok(relative) = path_from_package_root(&root.source) else {
            continue;
        };
        let source = indexed.source_root.join(&relative);
        let Ok(files) = collect_files_recursive(&source) else {
            continue;
        };
        for file in files
        {
            let Ok(relative_file) = file.strip_prefix(&source) else {
                continue;
            };
            let name = if relative_file.as_os_str().is_empty()
            {
                file.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default()
                    .to_string()
            }
            else
            {
                relative_file.to_string_lossy().replace('\\', "/")
            };
            let bootstrap_target_path_value = bootstrap_target_path(&root.target, &name);
            targets.push(bootstrap_target_path_value);
        }
    }
    return targets;
}

pub(in crate::workspace::compat) fn bootstrap_target_path(target_root: &str, relative: &str) -> String
{
    let base = normalize_path(target_root);
    if base.is_empty() || base == "."
    {
        return relative.to_string();
    }
    return format!("{}/{relative}", base.trim_end_matches('/'));
}

pub(in crate::workspace::compat) fn bootstrap_collisions_from(per_mod: &[(String, Vec<String>)]) -> Vec<BootstrapCollision>
{
    let mut owners: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for (id, targets) in per_mod
    {
        for target in targets
        {
            let identity = target.to_ascii_lowercase();
            let entry = owners
                .entry(identity)
                .or_insert_with(|| (target.clone(), Vec::new()));
            if !entry.1.iter().any(|provider| provider == id)
            {
                entry.1.push(id.clone());
            }
        }
    }
    let mut collisions: Vec<BootstrapCollision> = owners
        .into_values()
        .filter(|(_, providers)| providers.len() >= MIN_PROVIDERS_FOR_CONFLICT)
        .map(|(target, providers)| BootstrapCollision {
            target,
            providers,
            chosen: None,
        })
        .collect();
    collisions.sort_by(|left, right| left.target.cmp(&right.target));
    return collisions;
}

pub(in crate::workspace::compat) fn apply_bootstrap_choices(
    collisions: &mut [BootstrapCollision],
    choices: &BTreeMap<String, String>,
)
{
    for collision in collisions
    {
        collision.chosen = chosen_provider(&collision.target, &collision.providers, choices);
    }
}
