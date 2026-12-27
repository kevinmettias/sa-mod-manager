//! Whether a planned item may still be applied: its dependencies succeeded and the mod is still at the planned version.

use super::{UpdatePlanItem, Path, state_directory, safe_name, read_mod_config_json};

/// The dependency item(s) of `mod_id` whose update did not succeed.
pub(super) fn failed_dependencies<'a>(

    included: &[&'a UpdatePlanItem],

    unavailable: &std::collections::BTreeSet<String>,

    mod_id: &str,

) -> Vec<&'a str>

{

    return included

        .iter()

        .filter(|item| item.is_dependency)

        .filter(|item| item.dependency_of.iter().any(|dependent| dependent == mod_id))

        .map(|item| item.mod_id.as_str())

        .filter(|id| unavailable.contains(*id))

        .collect();

}

/// How a planned update stands against the mod as it is now. The plan
/// reviewed one mod at one version; a mod removed since, or moved to another
/// version some other way, is not what it reviewed.
pub(super) enum PlannedItemState
{
    /// Still at the version the plan updates from.
    AsPlanned,
    /// Already at the planned version, by an earlier apply of this plan.
    AlreadyApplied,
    /// Removed, or at a version the plan did not start from.
    Stale(String),
}

pub(super) fn planned_item_state(game_root: &Path, item: &UpdatePlanItem) -> PlannedItemState
{
    let config_path = state_directory(game_root)
        .join("mods")
        .join(safe_name(&item.mod_id))
        .join("mod.json");
    let Ok(config) = read_mod_config_json(&config_path) else {
        return PlannedItemState::Stale(format!(
            "`{}` is no longer installed; make a new plan",
            item.mod_id
        ));
    };
    // The installed version as the update check that made the plan read it.
    let installed = super::super::update_check::installed_release_version(&config);
    let planned_from = super::super::update_check::recorded_version(item.from_version.as_deref());
    if installed == planned_from
    {
        return PlannedItemState::AsPlanned;
    }
    if installed == super::super::update_check::recorded_version(Some(&item.to_version))
    {
        return PlannedItemState::AlreadyApplied;
    }
    return PlannedItemState::Stale(format!(
        "`{}` is at {} now, not the {} this plan updates from; make a new plan",
        item.mod_id,
        installed.as_deref().unwrap_or("no recorded version"),
        planned_from.as_deref().unwrap_or("unversioned build")
    ));
}
