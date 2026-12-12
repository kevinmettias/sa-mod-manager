
/// One game file that two or more mods' external-tool steps would write.
/// OpenIV packages declare these in `assembly.xml`; steps the manager cannot
/// read (or tools that do not declare targets) contribute nothing.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ManualStepTarget
{
    /// `archive::destination`, e.g. `update/update.rpf::common/data/ai/weapons.meta`.
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    /// The mod whose package the user decided to apply, when one is recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) chosen: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ManualStepTargetReport
{
    pub(crate) targets: Vec<ManualStepTarget>,
    /// Manifests that could not be read, so the caller knows the target list
    /// may be incomplete instead of assuming silence means no overlap.
    pub(crate) unreadable: Vec<String>,
}

/// One game file claimed twice in different ways: an enabled mod copies it, and
/// another enabled mod's external step (OpenIV) declares it writes the same
/// path. Load order cannot decide this — the step runs outside the manager and
/// overwrites whatever the copy produced — so it must be reported as a choice.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct CrossKindCollision
{
    pub(crate) target: String,
    /// Enabled mods that copy the file, in load order.
    pub(crate) copies: Vec<String>,
    /// Enabled mods whose external-tool steps declare the same file.
    pub(crate) steps: Vec<String>,
    /// The provider the user will use for this file, when one is recorded
    /// (`step-choice`); covers copy providers and step providers alike.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) chosen: Option<String>,
}

impl CrossKindCollision
{
    /// Every provider that could deliver the file: copies first, then steps.
    pub(crate) fn providers(&self) -> Vec<String>
    {
        let mut providers = self.copies.clone();
        for step in &self.steps
        {
            if !providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(step))
            {
                providers.push(step.clone());
            }
        }
        return providers;
    }
}

fn apply_bootstrap_choices(
    collisions: &mut [BootstrapCollision],
    choices: &BTreeMap<String, String>,
)
{
    for collision in collisions
    {
        collision.chosen = chosen_provider(&collision.target, &collision.providers, choices);
    }
}

/// Every game file claimed by both a copied root and an external-tool step.
/// Archive-internal step targets (`archive::destination`) and ModLoader virtual
/// paths are excluded: neither names a file another root copies to disk.
pub(crate) fn collect_cross_kind_collisions(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<CrossKindCollision>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let inventory = collect_manual_step_inventory(game_root, profile_name)?;
    let copies: Vec<(String, Vec<String>)> = index
        .entries
        .iter()
        .filter(|entry| !entry.target.to_ascii_lowercase().starts_with("modloader/"))
        .map(|entry| (entry.target.clone(), entry.providers.clone()))
        .collect();
    let mut collisions = cross_kind_collisions_from(&copies, &inventory.targets);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    if let Ok(profile) = read_profile_json(&profile_path)
    {
        apply_cross_kind_choices(&mut collisions, &step_choices_from_profile(&profile));
    }
    collisions.sort_by(|left, right| left.target.cmp(&right.target));
    return Ok(collisions);
}

fn cross_kind_collisions_from(
    copies: &[(String, Vec<String>)],
    steps: &[ManualStepTarget],
) -> Vec<CrossKindCollision>
{
    let copy_by_target: BTreeMap<String, Vec<String>> = copies
        .iter()
        .map(|(target, providers)| (target.to_ascii_lowercase(), providers.clone()))
        .collect();
    let mut collisions = Vec::new();
    for step in steps
    {
        let key = step.target.to_ascii_lowercase();
        if key.contains("::")
        {
            continue;
        }
        let Some(providers) = copy_by_target.get(&key)
        else
        {
            continue;
        };
        let mut steps = step.providers.clone();
        steps.sort();
        steps.dedup();
        collisions.push(CrossKindCollision {
            target: step.target.clone(),
            copies: providers.clone(),
            steps,
            chosen: None,
        });
    }
    return collisions;
}

fn apply_cross_kind_choices(
    collisions: &mut [CrossKindCollision],
    choices: &BTreeMap<String, String>,
)
{
    for collision in collisions
    {
        collision.chosen = chosen_provider(&collision.target, &collision.providers(), choices);
    }
}

/// Every game file two enabled mods' external steps would write, read from the
/// packages' own manifests (OpenIV `.oiv` today). Removal and save steps are
/// excluded for the same reason they are excluded from path collisions.
pub(crate) fn collect_manual_step_targets(
    game_root: &Path,
    profile_name: &str,
) -> Result<ManualStepTargetReport, AppError>
{
    return collect_step_targets(
        game_root,
        profile_name,
        SingleProviderFilter::SharedOnly,
    );
}

/// Every game file an enabled mod's external steps declare they write, whether
/// or not another mod writes it too — the complete inventory for asset views.
pub(crate) fn collect_manual_step_inventory(
    game_root: &Path,
    profile_name: &str,
) -> Result<ManualStepTargetReport, AppError>
{
    return collect_step_targets(
        game_root,
        profile_name,
        SingleProviderFilter::Include,
    );
}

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

/// Whether a step-target inventory keeps targets with a single provider.
#[derive(Clone, Copy)]
enum SingleProviderFilter
{
    Include,
    SharedOnly,
}

impl SingleProviderFilter
{
    fn has_single_inclusion(self) -> bool
    {
        return matches!(self, SingleProviderFilter::Include);
    }
}

/// Resolve a decision target that is not a shared external-tool step: a
/// copy-vs-step file (providers are copies plus the step's mod) or a duplicated
/// runtime/bootstrap file (providers are the mods that ship it).
fn resolve_non_step_choice_target(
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
fn chosen_provider(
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

fn collect_step_targets(
    game_root: &Path,
    profile_name: &str,
    single_providers: SingleProviderFilter,
) -> Result<ManualStepTargetReport, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&path)?;
    profile.mods.retain(|entry| entry.enabled);
    let mut per_mod: Vec<(String, Vec<String>)> = Vec::new();
    let mut unreadable = Vec::new();
    for entry in &profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        let mut targets = Vec::new();
        for payload in &config.manual_payloads
        {
            // A removal or save step does not compete for a game file; the
            // path test also covers payloads imported before the tool was
            // classified as `uninstall`.
            let excluded_step = payload.tool == "uninstall"
                || payload.tool == "game saves"
                || is_uninstall_path(&payload.path);
            let is_openiv_package = payload.path.to_ascii_lowercase().ends_with(".oiv");
            if excluded_step || !is_openiv_package
            {
                continue;
            }
            let Some(source_root) = &config.source_root else {
                continue;
            };
            let package = source_root.join(&payload.path);
            match oiv_payload_targets(&package)
            {
                OivPayloadTargets::Found(found) => targets.extend(found),
                OivPayloadTargets::Unreadable => {
                    unreadable.push(format!("{} ({})", payload.path, config.id));
                }
            }
        }
        per_mod.push((config.id, targets));
    }
    let mut targets = manual_step_targets_from(&per_mod, single_providers);
    apply_step_choices(&mut targets, &step_choices_from_profile(&profile));
    return Ok(ManualStepTargetReport {
        targets,
        unreadable,
    });
}

fn manual_step_targets_from(
    per_mod: &[(String, Vec<String>)],
    single_providers: SingleProviderFilter,
) -> Vec<ManualStepTarget>
{
    let include_single_provider = single_providers.has_single_inclusion();
    let mut owners: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
    for (id, targets) in per_mod
    {
        for target in targets
        {
            let entry = owners
                .entry(target.to_ascii_lowercase())
                .or_insert_with(|| (target.clone(), BTreeSet::new()));
            entry.1.insert(id.clone());
        }
    }
    let mut shared: Vec<ManualStepTarget> = owners
        .into_values()
        .filter(|(_, ids)| include_single_provider || ids.len() >= MIN_PROVIDERS_FOR_CONFLICT)
        .map(|(target, ids)| ManualStepTarget {
            target,
            providers: ids.into_iter().collect(),
            chosen: None,
        })
        .collect();
    shared.sort_by(|left, right| left.target.cmp(&right.target));
    return shared;
}

/// The profile's per-target decisions for shared external-tool steps:
/// `archive::destination` → mod id whose package should be applied. The
/// manager never applies the steps itself; the map records the user's choice
/// so every report agrees and resolved targets stop being reported as
/// undecided.
fn step_choices_from_profile(profile: &ProfileJson) -> BTreeMap<String, String>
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
