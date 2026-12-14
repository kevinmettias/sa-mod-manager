//! The user's recorded decision per shared target: setting, clearing and resolving them, and finding stale ones.

use super::{Path, ManualStepTarget, AppError, collect_manual_step_targets, load_profile_for_edit, write_profile_json, collect_cross_kind_collisions, collect_bootstrap_collisions, BTreeMap, ProfileJson, state_directory, read_profile_json, CrossKindCollision, BootstrapCollision};

/// Record which mod's package the user will apply for one shared target. The
/// target must currently be shared and the mod must be one of its providers,
/// so a typo cannot silently create a decision for nothing.
pub(crate) fn set_step_choice(
    game_root: &Path,
    profile_name: &str,
    target: &str,
    mod_id: &str,
) -> Result<ManualStepTarget, AppError>
{
    let report = collect_manual_step_targets(game_root, profile_name)?;
    let target = target.trim();
    if target.is_empty()
    {
        return Err(AppError::Usage(
            "step choice needs an external-tool target, copy-vs-step file, or duplicated bootstrap file".to_string(),
        ));
    }
    let resolved = match report
        .targets
        .into_iter()
        .find(|shared| shared.target.eq_ignore_ascii_case(target))
    {
        Some(shared) => (shared.target, shared.providers),
        None => resolve_non_step_choice_target(game_root, profile_name, target)?,
    };
    let Some(provider) = resolved
        .1
        .iter()
        .find(|provider| provider.eq_ignore_ascii_case(mod_id.trim()))
        .cloned()
    else {
        return Err(AppError::Usage(format!(
            "`{mod_id}` does not copy or write `{}` (providers: {})",
            resolved.0,
            resolved.1.join(", ")
        )));
    };
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let entry = profile
        .extra
        .entry("step_choices".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    let Some(object) = entry.as_object_mut() else {
        return Err(AppError::Usage(
            "profile step_choices field is not an object".to_string(),
        ));
    };
    object.insert(
        resolved.0.clone(),
        serde_json::Value::String(provider.clone()),
    );
    write_profile_json(game_root, &profile)?;
    return Ok(ManualStepTarget {
        target: resolved.0,
        providers: resolved.1,
        chosen: Some(provider),
    });
}

/// Resolve a decision target that is not a shared external-tool step: a
/// copy-vs-step file (providers are copies plus the step's mod) or a duplicated
/// runtime/bootstrap file (providers are the mods that ship it).
pub(in crate::workspace::compat) fn resolve_non_step_choice_target(
    game_root: &Path,
    profile_name: &str,
    target: &str,
) -> Result<(String, Vec<String>), AppError>
{
    let cross_kind = collect_cross_kind_collisions(game_root, profile_name)?;
    if let Some(collision) = cross_kind
        .into_iter()
        .find(|collision| collision.target.eq_ignore_ascii_case(target))
    {
        let providers = collision.providers();
        return Ok((collision.target, providers));
    }
    let bootstrap = collect_bootstrap_collisions(game_root, profile_name)?;
    let Some(collision) = bootstrap
        .into_iter()
        .find(|collision| collision.target.eq_ignore_ascii_case(target))
    else
    {
        return Err(AppError::Usage(format!(
            "`{target}` is not a shared external-tool target, copy-vs-step file, or duplicated bootstrap file in profile {profile_name}"
        )));
    };
    return Ok((collision.target, collision.providers));
}

/// Forget the decision for one target (matched case-insensitively), returning
/// the target text that was removed.
pub(crate) fn clear_step_choice(
    game_root: &Path,
    profile_name: &str,
    target: &str,
) -> Result<String, AppError>
{
    let target = target.trim();
    if target.is_empty()
    {
        return Err(AppError::Usage(
            "step choice needs an archive::destination target".to_string(),
        ));
    }
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let Some(object) = profile
        .extra
        .get_mut("step_choices")
        .and_then(serde_json::Value::as_object_mut)
    else {
        return Err(AppError::Usage(format!(
            "profile {profile_name} has no step choices"
        )));
    };
    let stored = object
        .keys()
        .find(|stored| stored.eq_ignore_ascii_case(target))
        .cloned();
    let Some(stored) = stored else {
        return Err(AppError::Usage(format!(
            "no step choice for `{target}` in profile {profile_name}"
        )));
    };
    object.remove(&stored);
    // Clearing the last decision removes the field entirely, so a profile the
    // user never annotated round-trips byte-identically.
    let empty = profile
        .extra
        .get("step_choices")
        .and_then(serde_json::Value::as_object)
        .map(|object| object.is_empty())
        .unwrap_or(false);
    if empty
    {
        profile.extra.remove("step_choices");
    }
    write_profile_json(game_root, &profile)?;
    return Ok(stored);
}

/// Apply recorded decisions to collisions; a choice naming a provider that no
/// longer copies or writes the file is ignored here and reported as stale by
/// `stale_step_choices`.
/// The recorded decision for a target, canonicalized to the provider spelling;
/// a choice naming a provider that no longer offers the file is ignored here
/// and reported as stale by `stale_step_choices`.
pub(in crate::workspace::compat) fn chosen_provider(
    target: &str,
    providers: &[String],
    choices: &BTreeMap<String, String>,
) -> Option<String>
{
    let chosen = choices.get(&target.to_ascii_lowercase())?;
    return providers
        .iter()
        .find(|provider| provider.eq_ignore_ascii_case(chosen))
        .cloned();
}

/// The profile's per-target decisions for shared external-tool steps:
/// `archive::destination` → mod id whose package should be applied. The
/// manager never applies the steps itself; the map records the user's choice
/// so every report agrees and resolved targets stop being reported as
/// undecided.
pub(in crate::workspace::compat) fn step_choices_from_profile(profile: &ProfileJson) -> BTreeMap<String, String>
{
    return profile
        .extra
        .get("step_choices")
        .and_then(serde_json::Value::as_object)
        .map(|object| {
            object
                .iter()
                .filter_map(|(target, chosen)| {
                    chosen
                        .as_str()
                        .map(|chosen| (target.to_ascii_lowercase(), chosen.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
}

/// `step_choices` entries that no longer match profile content: the target is
/// not shared any more, or the recorded mod no longer writes it. Such a
/// decision does nothing, yet the stored map looks like a resolved conflict.
pub(crate) fn stale_step_choices(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let choices = step_choices_from_profile(&profile);
    if choices.is_empty()
    {
        return Ok(Vec::new());
    }
    let report = collect_manual_step_targets(game_root, profile_name)?;
    let cross_kind = collect_cross_kind_collisions(game_root, profile_name)?;
    let bootstrap = collect_bootstrap_collisions(game_root, profile_name)?;
    let shared_by_lower: BTreeMap<String, &ManualStepTarget> = report
        .targets
        .iter()
        .map(|target| (target.target.to_ascii_lowercase(), target))
        .collect();
    let cross_by_lower: BTreeMap<String, &CrossKindCollision> = cross_kind
        .iter()
        .map(|collision| (collision.target.to_ascii_lowercase(), collision))
        .collect();
    let bootstrap_by_lower: BTreeMap<String, &BootstrapCollision> = bootstrap
        .iter()
        .map(|collision| (collision.target.to_ascii_lowercase(), collision))
        .collect();
    let mut problems = Vec::new();
    for (target, chosen) in choices
    {
        if let Some(shared) = shared_by_lower.get(&target)
        {
            let provider_exists = shared
                .providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(&chosen));
            if !provider_exists
            {
                problems.push(format!(
                    "step choice for `{}` names `{chosen}`, which no longer writes it (providers: {})",
                    shared.target,
                    shared.providers.join(", ")
                ));
            }
            continue;
        }
        // A copy-vs-step decision is valid against the union of copy and step
        // providers.
        if let Some(collision) = cross_by_lower.get(&target)
        {
            let providers = collision.providers();
            let provider_exists = providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(&chosen));
            if !provider_exists
            {
                problems.push(format!(
                    "step choice for `{}` names `{chosen}`, which no longer copies or writes it (providers: {})",
                    collision.target,
                    providers.join(", ")
                ));
            }
            continue;
        }
        // A runtime/bootstrap decision is valid against the mods that ship it.
        if let Some(collision) = bootstrap_by_lower.get(&target)
        {
            let provider_exists = collision
                .providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(&chosen));
            if !provider_exists
            {
                problems.push(format!(
                    "step choice for `{}` names `{chosen}`, which no longer ships it (providers: {})",
                    collision.target,
                    collision.providers.join(", ")
                ));
            }
            continue;
        }
        problems.push(format!(
            "step choice for `{target}` names no shared external-tool target, copy-vs-step file, or duplicated bootstrap file in profile {profile_name}"
        ));
    }
    return Ok(problems);
}
