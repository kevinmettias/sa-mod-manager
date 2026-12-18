//! Package files that neither a plan operation nor a manual payload covers, recovered as manual steps with the adapter's tool rule.

use super::{PackageReport, ManualPayload, InstallPlan, GameAdapterId, normalize_path, is_documentation_path, is_uninstall_path, option_group_for};

/// Package files that neither a plan operation nor a manual payload covers.
/// A readme instruction that refines a coarse package root can leave the rest
/// of that root out of the plan; those files must stay visible as manual
/// steps instead of vanishing.
pub(crate) fn recovered_manual_payloads(
    report: &PackageReport,
    payloads: &[ManualPayload],
    plan: &InstallPlan,
) -> Vec<ManualPayload>
{
    let context = crate::game::GameContext::resolve(&report.game_root);
    let adapter = context.adapter();
    let mut covered: Vec<String> = plan
        .operations
        .iter()
        .map(|operation| normalize_path(&operation.source_root).to_ascii_lowercase())
        .collect();
    covered.extend(
        payloads
            .iter()
            .map(|payload| normalize_path(&payload.path).to_ascii_lowercase()),
    );
    let mut recovered = Vec::new();
    for entry in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let lower = path.to_ascii_lowercase();
        if is_path_accounted(&covered, &lower) || is_documentation_path(&path)
        {
            continue;
        }
        if is_uninstall_path(&path)
        {
            continue;
        }
        if option_group_for(&path, &report.option_groups).is_some()
        {
            continue;
        }
        let rule = manual_rule_for(&context, adapter, &lower);
        recovered.push(ManualPayload {
            path,
            tool: rule.tool,
            reason: rule.reason,
            readme_evidence: None,
            choice_group: None,
        });
    }
    return recovered;
}

pub(super) fn is_path_accounted(sources: &[String], path: &str) -> bool
{
    return sources
        .iter()
        .any(|source| is_source_path_accounted(source, path));
}

pub(super) fn is_source_path_accounted(source: &str, path: &str) -> bool
{
    if source == "."
    {
        return true;
    }
    if source == path
    {
        return true;
    }
    return path.starts_with(&format!("{source}/"));
}

pub(super) fn manual_rule_for(
    context: &crate::game::GameContext,
    adapter: Option<GameAdapterId>,
    path_lower: &str,
) -> ManualRule
{
    if let Some((_, extension)) = path_lower.rsplit_once('.')
    {
        if let Some((tool, reason)) = context.manual_payload_rule(adapter, extension)
        {
            return ManualRule { tool: tool.to_string(), reason: reason.to_string() };
        }
        if adapter.is_none() && context.compatibility().is_none()
            && let Some((tool, reason)) = super::neutral_manual_rule(extension)
        {
            return ManualRule { tool: tool.to_string(), reason: reason.to_string() };
        }
    }
    return ManualRule {
        tool: "manual placement".to_string(),
        reason: "the plan does not install this file; follow the mod's instructions or place it manually"
            .to_string(),
    };
}

pub(super) struct ManualRule
{
    pub(super) tool: String,
    pub(super) reason: String,
}
