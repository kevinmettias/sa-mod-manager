//! Game files enabled mods' external-tool steps declare they write, read from the packages' own manifests (`OpenIV` today).

use super::{Serialize, Path, inspect_oiv_package, oiv_target_label, AppError, state_directory, read_profile_json, read_mod_config_json, is_uninstall_path, step_choices_from_profile, BTreeMap, BTreeSet, MIN_PROVIDERS_FOR_CONFLICT};

pub(in crate::workspace::compat) fn oiv_payload_targets(package: &Path) -> OivPayloadTargets
{
    let Ok(summary) = inspect_oiv_package(package) else {
        return OivPayloadTargets::Unreadable;
    };
    return OivPayloadTargets::Found(
        summary
            .targets
            .iter()
            .map(|target| oiv_target_label(&target.archive, &target.destination))
            .collect(),
    );
}

/// What an OpenIV payload yields for the step-target report.
pub(in crate::workspace::compat) enum OivPayloadTargets
{
    Found(Vec<String>),
    Unreadable,
}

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

/// Whether a step-target inventory keeps targets with a single provider.
#[derive(Clone, Copy)]
pub(in crate::workspace::compat) enum SingleProviderFilter
{
    Include,
    SharedOnly,
}

impl SingleProviderFilter
{
    pub(in crate::workspace::compat) fn has_single_inclusion(self) -> bool
    {
        return matches!(self, SingleProviderFilter::Include);
    }
}

pub(in crate::workspace::compat) fn collect_step_targets(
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
    let context = crate::game::GameContext::resolve(game_root);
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
            if excluded_step || !context.is_installer_package_path(&payload.path)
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

pub(in crate::workspace::compat) fn manual_step_targets_from(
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

/// Attach the profile's decisions to the shared targets, keyed
/// case-insensitively so a target's stored spelling cannot hide a decision.
pub(in crate::workspace::compat) fn apply_step_choices(targets: &mut [ManualStepTarget], choices: &BTreeMap<String, String>)
{
    let by_lower: BTreeMap<String, &String> = choices
        .iter()
        .map(|(target, chosen)| (target.to_ascii_lowercase(), chosen))
        .collect();
    for target in targets.iter_mut()
    {
        target.chosen = by_lower
            .get(&target.target.to_ascii_lowercase())
            .map(|chosen| (*chosen).clone());
    }
}
