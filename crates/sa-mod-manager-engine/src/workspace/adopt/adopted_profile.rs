//! Turns the adopt report into a profile that references the installed folders in place.

use super::{Serialize, Path, Activation, AppError, collect_adopt_report, safe_name, state_directory, read_profile_json, read_folder_loader_priorities, local_package_configs, adopt_roots_for, BTreeSet, adopt_existing_matched, AdoptMatchRequest, create_local_package, BTreeMap, live_folder, identity_root_overrides, ProfileRootOverride, ProfileModEntry, ProfileJson, write_profile_json, set_active_profile, OsStr};

/// Adopted entries follow existing profile entries at ModLoader priority 100.
pub(super) const BASE_LOAD_ORDER: i32 = 100;

/// Let package-declared executable plugins validate an adopt operation before
/// any local package, profile file or active selection is written.
fn validate_adopt(
    game_root: &Path,
    report: &super::AdoptReport,
    profile: &str,
    activate: bool,
    merge: bool,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_adopt_with_plugins(
        &spec.plugins,
        game_root,
        report,
        profile,
        activate,
        merge,
    );
}

pub(super) fn validate_adopt_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    report: &super::AdoptReport,
    profile: &str,
    activate: bool,
    merge: bool,
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateAdopt))
    {
        return Ok(());
    }
    let report_value = serde_json::to_value(report)
        .map_err(|err| AppError::Tool(format!("serialize adopt report: {err}")))?;
    let payload = serde_json::json!({
        "report": report_value,
        "profile": profile,
        "activate": activate,
        "merge": merge,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateAdopt)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateAdopt.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid adopt verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the adopt: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

/// Result of turning the installed ModLoader state into a draft profile.
#[derive(Clone, Debug, Serialize)]
pub struct AdoptApply
{
    pub profile: String,
    pub matched: usize,
    pub local: usize,
    pub skipped_bootstrap: usize,
    pub skipped_direct: usize,
    /// Folders already represented in the profile (merge runs only).
    pub skipped_existing: usize,
    /// Profile entries whose roots were retargeted to their live ModLoader
    /// folder (a per-profile identity root).
    pub identity_roots: usize,
}

/// Whether adoption adds to an existing profile or refuses to reuse it.
#[derive(Clone, Copy)]
pub enum ProfileMerge
{
    Merge,
    RefuseExisting,
}

impl ProfileMerge
{
    pub(super) fn is_merging(self) -> bool
    {
        return matches!(self, ProfileMerge::Merge);
    }
}

/// Create a profile that mirrors the installed `modloader/` folders without
/// copying files. Matched manager mods are referenced; unmatched folders get a
/// local-package manifest whose `source_root` is the live game folder, so a run
/// is a no-op copy (and disabling the entry never deletes game files).
pub fn apply_adopt(
    game_root: &Path,
    profile_name: &str,
    activate: Activation,
    merge: ProfileMerge,
) -> Result<AdoptApply, AppError>
{
    // A run's files in the game folder are not the user's installed mods.
    super::super::baseline::ensure_no_mods_in_place(game_root, "adopting the game folder's mods")?;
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
    validate_adopt(game_root, &report, &profile_name, activate, merge)?;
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
    let priorities = read_folder_loader_priorities(game_root);
    // A folder the user switched off in ModLoader is adopted switched off:
    // the profile mirrors what the game loads.
    let loader = crate::planning::LoaderRules::of_game(game_root);
    let load_rules = crate::planning::read_folder_loader_config(game_root).and_then(|ini| {
        let profiles = loader.profiles()?;
        let folders: Vec<String> =
            report.candidates.iter().map(|candidate| return candidate.folder.clone()).collect();
        return Some(profiles.load_rules(&ini, &profiles.active(&ini), crate::planning::RulesOf::Active, &folders));
    });
    let state = state_directory(game_root);
    let local_configs = local_package_configs(game_root);
    let roots = adopt_roots_for(game_root);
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
                    roots: roots.clone(),
                    entries: &mut entries,
                })?
                .is_some();
                identity_roots = identity_roots.saturating_add(usize::from(adopted));
                skipped_existing = skipped_existing.saturating_add(usize::from(!adopted));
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
            skipped_existing = skipped_existing.saturating_add(1);
            continue;
        }
        if is_local
        {
            local = local.saturating_add(1);
        }
        else
        {
            matched = matched.saturating_add(1);
        }
        let listed_order = i32::try_from(index).map_or(i32::MAX, |offset| BASE_LOAD_ORDER.saturating_add(offset));
        let load_order = priorities
            .as_ref()
            .map_or(listed_order, |priorities| priorities.for_folder(&candidate.folder));
        let mut root_overrides = BTreeMap::new();
        if !is_local
        {
            let live_folder_path = live_folder(candidate, &roots);
            let overrides = identity_root_overrides(&config_path, &live_folder_path)?;
            for (source, target) in overrides
            {
                identity_roots = identity_roots.saturating_add(1);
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
        skipped_bootstrap: report.bootstrap.len().saturating_add(report.root_plugins.len()),
        skipped_direct: report.direct_changes.len(),
        skipped_existing,
        identity_roots,
    });
}

pub(super) fn config_id(path: &Path) -> Option<String>
{
    return path
        .parent()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .map(str::to_string);
}
