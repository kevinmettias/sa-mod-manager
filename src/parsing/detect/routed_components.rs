//! Generic routed-component detector: every loaded package component rule that
//! names a placement strategy can claim matching content, with no per-game
//! detector function in the host.

use super::{CandidateDetection, InstallCandidate, BTreeSet, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, component_root, top_install_root};

pub(super) fn detect_routed_component_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    for rule in crate::settings::component_rules()
    {
        if !rule.route
        {
            continue;
        }
        let Some(strategy) = &rule.strategy
        else
        {
            continue;
        };
        let matched = if rule.root_only
        {
            let in_root = detection.parts.first().is_some_and(|part| {
                rule.contains
                    .iter()
                    .any(|word| part.eq_ignore_ascii_case(word))
                    || rule
                        .prefixes
                        .iter()
                        .any(|prefix| detection.lower.starts_with(prefix.as_str()))
            });
            in_root
                || rule
                    .suffixes
                    .iter()
                    .any(|suffix| detection.lower.ends_with(suffix.as_str()))
        }
        else
        {
            crate::parsing::is_component_rule_match(detection.lower, rule)
        };
        if !matched
        {
            continue;
        }
        let source_root = if rule.top_root
        {
            top_install_root(detection.path)
        }
        else
        {
            component_root(detection.path)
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
            detection.size,
            metadata,
        ));
    }
    return None;
}
