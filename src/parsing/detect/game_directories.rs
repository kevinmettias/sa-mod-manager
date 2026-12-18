//! Known game directories inside a path, and the source root that comes before them.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, Component, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, GameAdapterId, top_install_root};

pub(super) fn detect_game_directory_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let parts = detection.parts;
    if has_known_game_directory(parts, detection.adapter)
    {
        let notes = BTreeSet::new();
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::ModLoaderContent);
        let source_root = root_before_known_game_directory(path, detection.adapter);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root: &source_root,
                target: TargetStrategy::ModLoader,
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
pub(super) fn has_known_game_directory(parts: &[&str], adapter: Option<GameAdapterId>) -> bool
{
    if loose_game_folder_start(parts, adapter).is_some()
    {
        return true;
    }
    let gta_iv_or_v = adapter
        .map(|adapter| adapter.is_game_directories_below_root_only())
        .unwrap_or(false);
    return parts.iter().enumerate().any(|(index, part)| {
        if gta_iv_or_v && index == 0
        {
            return false;
        }
        matches!(
            *part,
            "data" | "models" | "text" | "anim" | "audio" | "movies" | "scripts" | "txd"
        )
    });
}

pub(super) fn root_before_known_game_directory(path: &str, adapter: Option<GameAdapterId>) -> String
{
    let gta_iv_or_v = adapter
        .map(|adapter| adapter.is_game_directories_below_root_only())
        .unwrap_or(false);
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    // A loose game folder (GTA IV's `pc/textures`) keeps the tree it starts:
    // the source runs through its first folder, which the game's overlay maps.
    let lower_parts: Vec<String> = parts.iter().map(|part| part.to_ascii_lowercase()).collect();
    let lower_refs: Vec<&str> = lower_parts.iter().map(String::as_str).collect();
    if let Some(start) = loose_game_folder_start(&lower_refs, adapter)
    {
        return parts.get(..=start).map_or_else(|| path.to_string(), |tree| tree.join("/"));
    }
    for (idx, part) in parts.iter().enumerate()
    {
        let lower = part.to_ascii_lowercase();
        if gta_iv_or_v && idx == 0
        {
            continue;
        }
        if matches!(
            lower.as_str(),
            "data" | "models" | "text" | "anim" | "audio" | "movies" | "scripts" | "txd"
        )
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
pub(super) fn loose_game_folder_start(parts: &[&str], adapter: Option<GameAdapterId>) -> Option<usize>
{
    let adapter = adapter?;
    let overlay = adapter.loose_overlay_folder();
    let start = adapter.loose_game_folders().iter().find_map(|folder| {
        let segments: Vec<&str> = folder.split('/').collect();
        return parts.windows(segments.len()).position(|window| window == segments.as_slice());
    })?;
    let in_overlay = parts.get(..start).is_some_and(|before| before.iter().any(|part| Some(*part) == overlay));
    return (!in_overlay).then_some(start);
}
