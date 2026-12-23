//! Game files one enabled mod copies while another mod's external-tool step writes them.

use super::{Serialize, Path, AppError, indexed_mods, build_content_index, collect_manual_step_inventory, state_directory, read_profile_json, step_choices_from_profile, ManualStepTarget, BTreeMap, chosen_provider};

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
        .filter(|entry| {
            return !entry
                .target
                .split('/')
                .next()
                .is_some_and(crate::constants::is_loader_folder_word);
        })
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

pub(in crate::workspace::compat) fn cross_kind_collisions_from(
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

pub(in crate::workspace::compat) fn apply_cross_kind_choices(
    collisions: &mut [CrossKindCollision],
    choices: &BTreeMap<String, String>,
)
{
    for collision in collisions
    {
        collision.chosen = chosen_provider(&collision.target, &collision.providers(), choices);
    }
}
