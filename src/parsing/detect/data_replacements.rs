//! Archive files, loose models and textures, loader data files and main-script files a package replaces.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, Component, component_root, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, top_install_root};

/// Wholesale archive files a package replaces (`.vpp_pc`) are a real install
/// target: the file is copied with a journal/backup after review approval. The
/// containing folder is kept, so `packfiles/pc/x.vpp_pc` stays there.
pub(super) fn detect_archive_file_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !detection.lower.ends_with(".vpp_pc")
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ImgReplacement);
    let mut notes = BTreeSet::new();
    notes.insert(
        "Wholesale archive replacement; requires review and is backed up before the run"
            .to_string(),
    );
    let source_root = component_root(detection.path);
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root,
            // Not "game root": that maps to the bootstrap kind, which runs never
            // execute. An archive file is a managed direct copy.
            target: TargetStrategy::ArchiveFile,
        },
        detection.size,
        metadata,
    ));
}

pub(super) fn detect_img_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if lower.contains("gta3.img/") || lower.ends_with(".dff") || lower.ends_with(".txd")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::ImgReplacement);
        // Mod Loader's std.stream injects loose DFF/TXD from the mod folder into
        // the correct archive automatically, so the default is the sandbox root;
        // a `gta3.img/` subfolder is only needed to pin a specific archive.
        let note = "Loose DFF/TXD load from the Mod Loader mod folder — std.stream routes them into the right archive; no gta3.img subfolder needed".to_string();
        notes.insert(note);
        let source_root = top_install_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: TargetStrategy::ModLoader,
            },
            size,
            metadata,
        ));
    }
    return None;
}

/// A loose data file the loader reads by name (`handling.cfg`, `vehicles.ide`).
/// Like a loose `.dff`, it loads from the mod's ModLoader folder wherever it
/// sits, so a handling mod shipping a bare `handling.cfg` is installable
/// content, not a manual placement.
pub(super) fn detect_loader_data_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !crate::game_strategies::is_loose_loader_data_file_with(
        detection.uses_modloader_runtime,
        detection.lower,
    )
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::ModLoaderContent);
    let mut notes = BTreeSet::new();
    notes.insert("Loose data file; ModLoader's std.data reads it by name from the mod folder".to_string());
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: top_install_root(detection.path),
            target: TargetStrategy::ModLoader,
        },
        detection.size,
        metadata,
    ));
}

pub(super) fn detect_script_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    if lower.ends_with(".scm") || lower.ends_with("script.img")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::ScriptData);
        let note = "Main script replacements conflict heavily with mission/story mods".to_string();
        notes.insert(note);
        let source_root = top_install_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: TargetStrategy::ModLoaderDataScript,
            },
            size,
            metadata,
        ));
    }

    return None;
}
