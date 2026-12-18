//! Loose override files and loose overlay content the adapter's game loads from its install folder.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget};

pub(super) const MIN_PATH_PARTS: usize = 2;

/// A loose override file the adapter's game loads from its install folder
/// (Saints Row's `.xtbl`/`.str2_pc`/`.asm_pc`). The file itself is the source
/// at the package's top level; inside a payload folder the folder is, so the
/// planner copies just that content and sibling delivery folders stay
/// mutually exclusive options.
pub(super) fn detect_loose_content_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let extension = detection.lower.rsplit_once('.')?.1;
    let matches = if let Some(compatibility) = detection.compatibility
    {
        compatibility
            .content
            .loose_extensions
            .iter()
            .any(|known| known == extension)
    }
    else
    {
        let adapter = detection.adapter?;
        adapter.loose_content_extensions().contains(&extension)
    };
    if !matches
    {
        return None;
    }
    let source_root = loose_content_source_root(detection.original_parts);
    let component_paths = BTreeSet::new();
    let mut notes = BTreeSet::new();
    notes.insert(format!(
        "Loose .{extension} override; the game loads it from the install folder"
    ));
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target: TargetStrategy::LooseContent,
        },
        detection.size,
        metadata,
    ));
}

/// The file for a top-level loose override (beside the package wrapper or at
/// the package root), or the containing folder for nested payloads.
pub(super) fn loose_content_source_root(parts: &[&str]) -> String
{
    if parts.len() <= MIN_PATH_PARTS
    {
        return parts.join("/");
    }
    return parts
        .split_last()
        .map_or_else(|| parts.join("/"), |(_, folders)| folders.join("/"));
}

/// A file inside the adapter's loose overlay folder (GTA IV `update/`) is a
/// copy into that folder: the overlay loads replacement files and whole `.img`
/// archives as they are, so an uncovered `.img`/`.wtd` there is not an OpenIV
/// step. Only files no game-tree detector claimed reach this rule, so
/// `update/common/data/...` keeps its existing root. The source is the
/// containing folder (or the file itself when it sits directly in the overlay
/// folder), so the planner keeps the tree below `update/` and a copy never
/// widens to the whole overlay. An OpenIV package or a binary patch there is
/// still a tool step.
pub(super) fn detect_loose_overlay_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let folder = if let Some(compatibility) = detection.compatibility
    {
        compatibility.content.loose_overlay_folder.as_deref()?
    }
    else
    {
        detection.adapter?.loose_overlay_folder()?
    };
    let file_index = detection.parts.len().checked_sub(1)?;
    let overlay_index = detection.parts.iter().position(|part| *part == folder)?;
    let depth_below_overlay = file_index.checked_sub(overlay_index).filter(|depth| *depth > 0)?;
    let extension = detection
        .lower
        .rsplit_once('.')
        .map(|(_, extension)| extension)
        .unwrap_or("");
    let tool_step = if let Some(compatibility) = detection.compatibility
    {
        compatibility
            .tool_step_extensions
            .iter()
            .any(|known| known == extension)
    }
    else
    {
        detection
            .adapter
            .is_some_and(|adapter| adapter.is_tool_step_extension(extension))
    };
    if tool_step
    {
        return None;
    }
    let directly_in_overlay = depth_below_overlay == 1;
    let source_end = if directly_in_overlay
    {
        detection.original_parts.len()
    }
    else
    {
        file_index
    };
    let source_root = detection.original_parts.get(..source_end)?.join("/");
    let mut notes = BTreeSet::new();
    notes.insert(format!(
        "Loose {folder}/ overlay content; the game loads it, whole archives included, from there"
    ));
    let metadata = CandidateMetadata {
        component_paths: BTreeSet::new(),
        notes,
    };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: &source_root,
            target: TargetStrategy::LooseOverlay,
        },
        detection.size,
        metadata,
    ));
}
