//! Manual payloads the final install plan does not already cover.

use super::{PackageReport, InstallPlan, ManualPayload, normalize_path};

/// Manual steps the final plan does not already install. Analysis does not
/// know which readme rules the plan accepts; a file a planned operation
/// installs is not a manual step, so every consumer of the report filters it
/// here (mod config, import summary).
pub(crate) fn manual_payloads_not_planned<'a>(
    report: &'a PackageReport,
    plan: &InstallPlan,
) -> Vec<&'a ManualPayload>
{
    let context = crate::game::GameContext::resolve(&plan.game_root);
    return report
        .manual_payloads
        .iter()
        .filter(|payload| !is_payload_planned(payload, plan, &context))
        .collect();
}

pub(super) fn is_payload_planned(
    payload: &ManualPayload,
    plan: &InstallPlan,
    context: &crate::game::GameContext,
) -> bool
{
    let adapter = context.adapter();
    // Save data is never materialized by an operation (copy-time guard), so it
    // stays a manual step even when a readme root names the folder.
    if payload.tool == "game saves"
    {
        return false;
    }
    let path = normalize_path(&payload.path).to_ascii_lowercase();
    // A copy never applies these, so a planned folder holding one still
    // leaves the step to do: an installer package is applied by its tool (the
    // game never reads it loose), and a game executable is a protected file no
    // run copies.
    let installer_package = path
        .rsplit_once('.')
        .is_some_and(|(_, extension)| context.is_installer_package_extension(adapter, extension));
    if installer_package || payload.tool == "game executable"
    {
        return false;
    }
    // A copied GTA V add-on pack still has to be listed in dlclist.xml.
    if context.needs_pack_listing(adapter, &plan.game_root, &path)
    {
        return false;
    }
    return plan.operations.iter().any(|operation| {
        let source = normalize_path(&operation.source_root).to_ascii_lowercase();
        source == "."
            || path == source
            || path.starts_with(&format!("{source}/"))
            // A synthesized folder entry is covered when the plan installs
            // some path inside it.
            || source.starts_with(&format!("{path}/"))
    });
}
