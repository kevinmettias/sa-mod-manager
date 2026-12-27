// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
/// A manual step needs at least two sibling packages to be shared.
const MIN_SIBLINGS: usize = 2;
use crate::prelude::{
    BTreeSet, InstallPlan, ManualPayload, PackageReport, normalize_path,
    recovered_manual_payloads,
};


/// The manual steps this plan leaves for a person: everything the plan does
/// not cover, minus steps that belong to an option the plan did not select.
/// The config writer and the import summary both use this so they cannot
/// disagree about what a run will ask the owner to do.
pub(crate) fn final_manual_payloads(
    report: &PackageReport,
    plan: &InstallPlan,
) -> Vec<ManualPayload>
{
pub(crate)     use super::mod_config::manual_payloads_not_planned;
    let mut payloads: Vec<ManualPayload> = manual_payloads_not_planned(report, plan)
        .into_iter()
        .filter(|payload| !is_payload_in_unselected_option(report, plan, payload))
        .cloned()
        .collect();
    // A refined readme root can leave part of a coarse package root out of the
    // plan; record those files as manual steps rather than dropping them.
    let recovered_manual_payloads_value = recovered_manual_payloads(report, &payloads, plan);
    payloads.extend(recovered_manual_payloads_value);
    payloads.retain(|payload| !is_payload_in_unselected_option(report, plan, payload));
    return payloads;
}

/// A manual step inside an option folder the stored plan did not select: it
/// belongs to the variant the owner declined, so it is not part of this
/// package's requirements. A step covered by a selected option (that option or
/// a parent of it) is kept, unless it sits in a sibling choice group below the
/// parent that was not itself chosen — the parent selects the payload, not the
/// choice between alternatives inside it.
fn is_payload_in_unselected_option(
    report: &PackageReport,
    plan: &InstallPlan,
    payload: &ManualPayload,
) -> bool
{
    let path = normalize_path(&payload.path).to_ascii_lowercase();
    let selected: BTreeSet<String> = plan
        .included_options
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .collect();
    let groups: Vec<String> = report
        .option_groups
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .filter(|option| !option.is_empty())
        .collect();
    for include in &selected
    {
        for group in &groups
        {
            let nested = group.starts_with(&format!("{include}/")) && group != include;
            if !nested
            {
                continue;
            }
            let parent = parent_path(group);
            if parent == include
            {
                continue;
            }
            let siblings = groups
                .iter()
                .filter(|other| {
                    parent_path(other) == parent && other.starts_with(&format!("{include}/"))
                })
                .count();
            if siblings < MIN_SIBLINGS
            {
                continue;
            }
            let chosen = selected.iter().any(|option| group == option);
            if chosen
            {
                continue;
            }
            if is_path_inside(&path, group)
            {
                return true;
            }
        }
    }
    let covered = selected
        .iter()
        .any(|option| is_path_inside(&path, option));
    if covered
    {
        return false;
    }
    return groups.iter().any(|group| is_path_inside(&path, group));
}

/// The parent folder of an option path, empty at the top level.
fn parent_path(path: &str) -> &str
{
    return path
        .rsplit_once('/')
        .map(|(parent, _)| parent)
        .unwrap_or("");
}

/// Whether `path` is `group` or lives below it.
fn is_path_inside(path: &str, group: &str) -> bool
{
    return path == group || path.starts_with(&format!("{group}/"));
}

