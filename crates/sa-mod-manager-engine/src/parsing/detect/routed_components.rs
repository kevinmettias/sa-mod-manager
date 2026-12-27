//! Routed components: every loaded component rule that names a placement strategy can claim
//! matching content, with no per-game detector function in the host.

use super::{CandidateDetection, InstallCandidate, BTreeSet, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, component_root, top_install_root};
use crate::prelude::ComponentRule;

pub(super) fn detect_routed_component_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    return crate::settings::component_rules()
        .iter()
        .find_map(|rule| return routed_component_candidate(rule, detection.path, detection.size));
}

/// The candidate `rule` makes of the file at `path`. `None` when the file does not match, and for a
/// rule that recognises content without saying where it goes.
pub(crate) fn routed_component_candidate(
    rule: &ComponentRule,
    path: &str,
    size: u64,
) -> Option<InstallCandidate>
{
    if !rule.route
    {
        return None;
    }
    let strategy = rule.strategy.as_ref()?;
    let lower = path.to_ascii_lowercase();
    let is_matched = if rule.root_only
    {
        is_matched_at_the_root(rule, &lower)
    }
    else
    {
        crate::parsing::is_component_rule_match(&lower, rule)
    };
    if !is_matched
    {
        return None;
    }
    let source_root = if rule.top_root
    {
        top_install_root(path)
    }
    else
    {
        component_root(path)
    };
    let mut component_paths = BTreeSet::new();
    component_paths.insert(rule.component.clone());
    let mut notes = BTreeSet::new();
    if let Some(note) = &rule.note
    {
        notes.insert(note.clone());
    }
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root,
            target: strategy.clone(),
        },
        size,
        metadata,
    ));
}

/// A word of the rule names the top folder, or the start or the end of the path fits.
fn is_matched_at_the_root(rule: &ComponentRule, lower: &str) -> bool
{
    let top_folder = lower.split('/').find(|part| return !part.is_empty());
    return top_folder.is_some_and(|part| {
        return rule.contains.iter().any(|word| return part.eq_ignore_ascii_case(word))
            || rule.prefixes.iter().any(|prefix| return lower.starts_with(prefix.as_str()));
    }) || rule.suffixes.iter().any(|suffix| return lower.ends_with(suffix.as_str()));
}
