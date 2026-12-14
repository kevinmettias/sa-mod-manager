//! The finding each catalog rule kind raises, and the evidence behind it.

use super::{Path, BTreeSet, CompatFinding, is_id_match, has_profile_file_ignore, CompatFix, state_directory, collect_files_recursive, OsStr};

/// The finding an `ignore_file` rule raises when a matched mod ships the file
/// and the profile does not ignore it.
pub(in crate::workspace::compat) fn ignore_file_finding(
    game_root: &Path,
    profile_name: &str,
    rule: &super::super::super::rules::CompatRule,
    ids: &BTreeSet<String>,
) -> Option<CompatFinding>
{
    let file = rule.file.as_deref()?;
    let targets: Vec<String> = ids
        .iter()
        .filter(|id| rule.target.iter().any(|token| is_id_match(id, token)))
        .cloned()
        .collect();
    let present = targets
        .iter()
        .any(|id| has_library_file(game_root, id, file));
    if !present || has_profile_file_ignore(game_root, profile_name, file)
    {
        return None;
    }
    let mut evidence = rule_evidence(rule, ids);
    evidence.push(format!("{} is not in IgnoreFiles for this profile", file));
    return Some(rule_finding(rule, evidence));
}

/// The finding a `requires` rule raises when neither a mod nor an installed
/// dependency satisfies it.
pub(in crate::workspace::compat) fn requires_finding(
    game_root: &Path,
    rule: &super::super::super::rules::CompatRule,
    ids: &BTreeSet<String>,
) -> Option<CompatFinding>
{
    let required = rule.requires.as_deref()?;
    let satisfied_by_mod = ids.iter().any(|id| is_id_match(id, required));
    // `=` marks the id as exact; the catalog's ids carry no marker, so it is
    // stripped before the lookup, as preflight does.
    let dependency_id = required.trim().trim_start_matches('=').trim();
    let satisfied_by_dependency =
        super::super::super::dependencies::collect_dependency_status(game_root)
            .into_iter()
            .any(|status| status.id.eq_ignore_ascii_case(dependency_id) && status.found);
    if satisfied_by_mod || satisfied_by_dependency
    {
        return None;
    }
    let mut evidence = rule.evidence.clone();
    evidence.push(format!("missing dependency: {required}"));
    return Some(rule_finding(rule, evidence));
}

/// The evidence for a `priority_above` rule violated by the current priorities.
pub(in crate::workspace::compat) fn priority_order_evidence(
    rule: &super::super::super::rules::CompatRule,
    game_root: &Path,
    profile_name: &str,
) -> Option<Vec<String>>
{
    let above = rule.above.as_deref()?;
    let below = rule.below.as_deref()?;
    let priorities = super::super::super::modloader_priority::profile_modloader_priorities(game_root, profile_name)?;
    let above_priority = folders_named_by(&priorities, above).first().map(|(_, value)| *value);
    let below_priority = folders_named_by(&priorities, below).first().map(|(_, value)| *value);
    let (Some(above_priority), Some(below_priority)) = (above_priority, below_priority)
    else
    {
        return None;
    };
    if above_priority > below_priority
    {
        return None;
    }
    let mut evidence = rule.evidence.clone();
    evidence.push(format!("{above}={above_priority}, {below}={below_priority}"));
    return Some(evidence);
}

/// The ModLoader folders, with their priorities, that a `priority_above` rule
/// names by `fragment`: every folder whose name contains it.
pub(in crate::workspace::compat) fn folders_named_by(priorities: &crate::planning::ModLoaderPriorities, fragment: &str) -> Vec<(String, i32)>
{
    let fragment = fragment.to_lowercase();
    return priorities
        .by_folder
        .iter()
        .filter(|(folder, _)| folder.to_lowercase().contains(&fragment))
        .map(|(folder, value)| (folder.clone(), *value))
        .collect();
}

/// Rule evidence plus the enabled mod ids the rule matched. A blocker that
/// says "do not enable both" is only actionable when it names which two.
pub(in crate::workspace::compat) fn rule_evidence(rule: &super::super::super::rules::CompatRule, ids: &BTreeSet<String>) -> Vec<String>
{
    let mut evidence = rule.evidence.clone();
    let matched: Vec<&String> = ids
        .iter()
        .filter(|id| {
            rule.when.iter().any(|token| is_id_match(id, token))
                || rule.target.iter().any(|token| is_id_match(id, token))
        })
        .collect();
    if !matched.is_empty()
    {
        let matched: Vec<&str> = matched.iter().map(|id| id.as_str()).collect();
        evidence.push(format!("enabled: {}", matched.join(", ")));
    }
    return evidence;
}

pub(in crate::workspace::compat) fn rule_finding(rule: &super::super::super::rules::CompatRule, evidence: Vec<String>) -> CompatFinding
{
    return CompatFinding {
        rule: rule.id.clone(),
        kind: rule.kind.clone(),
        severity: rule.severity.clone(),
        message: rule.message.clone(),
        evidence,
        fix: rule.fix.as_ref().map(|fix| CompatFix {
            kind: fix.kind.clone(),
            file: fix.file.clone(),
            above: fix.above.clone(),
            below: fix.below.clone(),
        }),
    };
}

pub(in crate::workspace::compat) fn has_library_file(game_root: &Path, mod_id: &str, file: &str) -> bool
{
    let source = state_directory(game_root)
        .join("library")
        .join(mod_id)
        .join("source");
    return collect_files_recursive(&source)
        .map(|files| {
            files.iter().any(|path| {
                path.file_name()
                    .and_then(OsStr::to_str)
                    .map(|name| name.eq_ignore_ascii_case(file))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);
}
