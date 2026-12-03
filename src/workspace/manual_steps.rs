use crate::prelude::{
    BTreeSet, InstallPlan, ManualPayload, PackageReport, normalize_path,
    recovered_manual_payloads,
};
use super::mod_config::manual_payloads_not_planned;

/// A manual step inside an option folder the stored plan did not select: it
/// belongs to the variant the owner declined, so it is not part of this
/// package's requirements. A step covered by a selected option (that option or
/// a parent of it) is kept.
fn payload_in_unselected_option(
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
    let covered = selected
        .iter()
        .any(|option| path == *option || path.starts_with(&format!("{option}/")));
    if covered
    {
        return false;
    }
    return report.option_groups.iter().any(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        !option.is_empty() && (path == option || path.starts_with(&format!("{option}/")))
    });
}

/// The manual steps this plan leaves for a person: everything the plan does
/// not cover, minus steps that belong to an option the plan did not select.
/// The config writer and the import summary both use this so they cannot
/// disagree about what a run will ask the owner to do.
pub(crate) fn final_manual_payloads(
    report: &PackageReport,
    plan: &InstallPlan,
) -> Vec<ManualPayload>
{
    let mut payloads: Vec<ManualPayload> = manual_payloads_not_planned(report, plan)
        .into_iter()
        .filter(|payload| !payload_in_unselected_option(report, plan, payload))
        .cloned()
        .collect();
    // A refined readme root can leave part of a coarse package root out of the
    // plan; record those files as manual steps rather than dropping them.
    payloads.extend(recovered_manual_payloads(report, &payloads, plan));
    payloads.retain(|payload| !payload_in_unselected_option(report, plan, payload));
    return payloads;
}

