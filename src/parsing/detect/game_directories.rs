//! Known game directories inside a path, and the source root that comes before them.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, top_install_root};
use super::candidate_assembly::{component_for_role, component_target_for_role};

pub(super) fn detect_game_directory_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let parts = detection.parts;
    if has_known_game_directory(parts, detection.compatibility, detection.game_directories)
    {
        let notes = BTreeSet::new();
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        if let Some(component) = component_for_role("loader-content")
        {
            component_paths.insert(component);
        }
        let source_root = root_before_known_game_directory(
            path,
            detection.compatibility,
            detection.game_directories,
        );
        let metadata = CandidateMetadata { component_paths, notes };
        // domain-vocabulary: allow: candidate report label for the package-declared loader route
        let target = component_target_for_role("loader", Some("modloader/<mod>"))?;
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root: &source_root,
                target,
            },
            size,
            metadata,
        ));
    }
    return None;
}

/// Whether a path segment names a known game directory. These names are SA
/// vocabulary; GTA IV/V game trees start with `common`/`pc`/`update`/`x64`, so
/// a top-level `Data/` there is tool data, not a mod tree. Nested segments
/// (`update/common/data/…`) still count for every adapter.
pub(super) fn has_known_game_directory(
    parts: &[&str],
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
    game_directories: &[String],
) -> bool
{
    if loose_game_folder_start(parts, compatibility).is_some()
    {
        return true;
    }
    let directories_below_root_only = game_directories_below_root_only(compatibility);
    return parts.iter().enumerate().any(|(index, part)| {
        if directories_below_root_only && index == 0
        {
            return false;
        }
        is_declared_game_directory(part, game_directories)
    });
}

fn is_declared_game_directory(part: &str, game_directories: &[String]) -> bool
{
    let lower = part.to_ascii_lowercase();
    return game_directories
        .iter()
        .any(|folder| folder.eq_ignore_ascii_case(&lower));
}

fn game_directories_below_root_only(
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
) -> bool
{
    return compatibility
        .is_some_and(|compatibility| compatibility.content.game_directories_below_root_only);
}

fn loose_overlay_folder<'a>(
    compatibility: Option<&'a crate::capabilities::package_store::CompatibilitySpec>,
) -> Option<&'a str>
{
    return compatibility.and_then(|compatibility| compatibility.content.loose_overlay_folder.as_deref());
}

pub(super) fn root_before_known_game_directory(
    path: &str,
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
    game_directories: &[String],
) -> String
{
    let directories_below_root_only = game_directories_below_root_only(compatibility);
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    // A loose game folder (GTA IV's `pc/textures`) keeps the tree it starts:
    // the source runs through its first folder, which the game's overlay maps.
    let lower_parts: Vec<String> = parts.iter().map(|part| part.to_ascii_lowercase()).collect();
    let lower_refs: Vec<&str> = lower_parts.iter().map(String::as_str).collect();
    if let Some(start) = loose_game_folder_start(&lower_refs, compatibility)
    {
        return parts.get(..=start).map_or_else(|| path.to_string(), |tree| tree.join("/"));
    }
    for (idx, part) in parts.iter().enumerate()
    {
        let lower = part.to_ascii_lowercase();
        if directories_below_root_only && idx == 0
        {
            continue;
        }
        if is_declared_game_directory(&lower, game_directories)
        {
            if idx == 0
            {
                return ".".to_string();
            }
            return parts.get(..idx).map_or_else(|| path.to_string(), |tree| tree.join("/"));
        }
    }
    return top_install_root(path).to_string();
}

/// Where in a path's (lower-case) segments one of the adapter's loose game
/// folders starts, at any depth below a wrapper. A path inside the adapter's
/// loose overlay folder (GTA IV's `update/`) is that overlay's, not the
/// game folder's.
pub(super) fn loose_game_folder_start(
    parts: &[&str],
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
) -> Option<usize>
{
    let compatibility = compatibility?;
    let start = compatibility
        .content
        .loose_game_folders
        .iter()
        .find_map(|folder| {
            let segments: Vec<&str> = folder.split('/').collect();
            return parts
                .windows(segments.len())
                .position(|window| window == segments.as_slice());
        })?;
    let overlay = loose_overlay_folder(Some(compatibility));
    let in_overlay = parts
        .get(..start)
        .is_some_and(|before| before.iter().any(|part| Some(*part) == overlay));
    return (!in_overlay).then_some(start);
}
