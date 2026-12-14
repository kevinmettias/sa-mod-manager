//! ModLoader trees, at the package root or below wrapper folders, and the ModLoader runtime ASI.

use super::{CandidateDetection, InstallCandidate, BTreeSet, Component, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, DETECTION_OFFSET};

pub(super) fn detect_modloader_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    // The ModLoader tree can sit under wrapper folders ("To copy to game
    // folder", an author folder, a locale folder). Find the overlay wherever it
    // starts so its contents are not flattened or nested twice.
    if let Some(index) = detection.parts.iter().position(|part| is_modloader_segment(part))
    {
        if index == 0
        {
            return Some(modloader_content_candidate(detection));
        }
        return Some(nested_modloader_content_candidate(detection, index));
    }
    if detection.lower.ends_with(".asi") && detection.lower.contains("modloader")
    {
        return Some(modloader_runtime_candidate(detection));
    }
    return None;
}

/// A folder naming the ModLoader tree may be phrased (`to modloader`, `put in
/// Mod Loader`), not only be the bare word. A whole-token match keeps unrelated
/// names such as `ModLoaderAlternative` from being mistaken for the tree.
pub(super) fn is_modloader_segment(part: &str) -> bool
{
    if part == "modloader"
    {
        return true;
    }
    return part
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| token == "modloader");
}

pub(super) fn modloader_content_candidate(detection: &CandidateDetection) -> InstallCandidate
{
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ModLoaderContent);
    let notes = BTreeSet::new();
    let source_root = modloader_content_source_root(detection);
    let metadata = CandidateMetadata { component_paths, notes };
    return install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target: "modloader content",
        },
        detection.size,
        metadata,
    );
}

pub(super) fn modloader_content_source_root(detection: &CandidateDetection) -> String
{
    if detection.original_parts.len() > 1
    {
        return format!(
            "{}/{}",
            detection.original_parts[0], detection.original_parts[1]
        );
    }
    return detection
        .original_parts
        .first()
        .copied()
        .unwrap_or(detection.path)
        .to_string();
}

pub(super) fn nested_modloader_content_candidate(
    detection: &CandidateDetection,
    index: usize,
) -> InstallCandidate
{
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ModLoaderContent);
    let notes = BTreeSet::new();
    // Keep the mod folder immediately under `modloader` when there is one; the
    // planner prefixes its own package folder, so the mod lands as
    // modloader/<package>/<contents>.
    let end = (index + DETECTION_OFFSET).min(detection.original_parts.len());
    let source_root = detection.original_parts[..end].join("/");
    let metadata = CandidateMetadata { component_paths, notes };
    return install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target: "modloader content",
        },
        detection.size,
        metadata,
    );
}

pub(super) fn modloader_runtime_candidate(detection: &CandidateDetection) -> InstallCandidate
{
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ModLoader);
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
            target: "game root",
        },
        detection.size,
        metadata,
    );
}
