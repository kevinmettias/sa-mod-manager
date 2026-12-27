//! ModLoader trees, at the package root or below wrapper folders, and the ModLoader runtime ASI.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, DETECTION_OFFSET};
use super::candidate_assembly::{component_target_for_role, component_for_role};

pub(super) fn detect_folder_loader_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !crate::parsing::component_rule_matches_role(detection.lower, "loader")
        && !crate::parsing::component_rule_matches_role(detection.lower, "loader-content")
    {
        return None;
    }
    // The ModLoader tree can sit under wrapper folders ("To copy to game
    // folder", an author folder, a locale folder). Find the overlay wherever it
    // starts so its contents are not flattened or nested twice.
    if let Some(index) = detection.parts.iter().position(|part| is_folder_loader_segment(part))
    {
        if index == 0
        {
            return folder_loader_content_candidate(detection);
        }
        return nested_folder_loader_content_candidate(detection, index);
    }
    if crate::declared_names::has_plugin_extension(detection.lower)
        && crate::parsing::component_rule_matches_role(detection.lower, "loader")
    {
        return Some(folder_loader_runtime_candidate(detection));
    }
    return None;
}

/// A folder naming the ModLoader tree may be phrased (`to modloader`, `put in
/// Mod Loader`), not only be the bare word. The words come from the loaded
/// package's component rule; a whole-token match keeps unrelated names such
/// as `ModLoaderAlternative` from being mistaken for the tree.
pub(super) fn is_folder_loader_segment(part: &str) -> bool
{
    let words = crate::declared_names::loader_component_words();
    return words.iter().any(|word| {
        part == word
            || part
                .split(|character: char| !character.is_ascii_alphanumeric())
                .any(|token| token == word.as_str())
    });
}

fn loader_content_label() -> String
{
    let folder = crate::declared_names::loader_component_words()
        .first()
        .cloned()
        .unwrap_or_else(|| return "loader".to_string());
    return format!("{folder} content");
}

pub(super) fn folder_loader_content_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let label = loader_content_label();
    let target = component_target_for_role("loader", Some(&label))?;
    let mut component_paths = BTreeSet::new();
    component_paths.insert(component_for_role("loader-content")?);
    let notes = BTreeSet::new();
    let source_root = folder_loader_content_source_root(detection);
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target,
        },
        detection.size,
        metadata,
    ));
}

pub(super) fn folder_loader_content_source_root(detection: &CandidateDetection) -> String
{
    if let [first, second, ..] = detection.original_parts
    {
        return format!("{first}/{second}");
    }
    return detection
        .original_parts
        .first()
        .copied()
        .unwrap_or(detection.path)
        .to_string();
}

pub(super) fn nested_folder_loader_content_candidate(
    detection: &CandidateDetection,
    index: usize,
) -> Option<InstallCandidate>
{
    let label = loader_content_label();
    let target = component_target_for_role("loader", Some(&label))?;
    let mut component_paths = BTreeSet::new();
    component_paths.insert(component_for_role("loader-content")?);
    let notes = BTreeSet::new();
    // Keep the mod folder immediately under `modloader` when there is one; the
    // planner prefixes its own package folder, so the mod lands as
    // modloader/<package>/<contents>.
    let end = index.saturating_add(DETECTION_OFFSET);
    let kept = detection.original_parts.get(..end).unwrap_or(detection.original_parts);
    let source_root = kept.join("/");
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target,
        },
        detection.size,
        metadata,
    ));
}

pub(super) fn folder_loader_runtime_candidate(detection: &CandidateDetection) -> InstallCandidate
{
    let mut component_paths = BTreeSet::new();
    if let Some(component) = component_for_role("loader")
    {
        component_paths.insert(component);
    }
    let notes = BTreeSet::new();
    // The runtime candidate is the .asi file itself, even inside a wrapper
    // folder; copying the wrapper to the game root would move unrelated files.
    let source_root = if detection.original_parts.len() > 1
    {
        detection.path
    }
    else
    {
        detection
            .original_parts
            .first()
            .copied()
            .unwrap_or(detection.path)
    };
    let metadata = CandidateMetadata { component_paths, notes };
    return install_candidate_from_detection(
        DetectedInstallTarget {
            source_root,
            target: TargetStrategy::GAME_ROOT,
        },
        detection.size,
        metadata,
    );
}
