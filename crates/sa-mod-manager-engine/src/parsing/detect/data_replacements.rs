//! Archive files, loose models and textures, loader data files and main-script files a package replaces.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, component_root, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, top_install_root};
use super::candidate_assembly::{component_for_role, component_target_for_role};

/// Wholesale archive files a package replaces (`.vpp_pc`) are a real install
/// target: the file is copied with a journal/backup after review approval. The
/// containing folder is kept, so `packfiles/pc/x.vpp_pc` stays there.
pub(super) fn detect_archive_file_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let compatibility = detection.compatibility?;
    if !compatibility
        .content
        .wholesale_archive_suffixes
        .iter()
        .any(|suffix| detection.lower.ends_with(suffix.as_str()))
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    if let Some(component) = component_for_role("archive-replacement")
    {
        component_paths.insert(component);
    }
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
            target: TargetStrategy::ARCHIVE_FILE,
        },
        detection.size,
        metadata,
    ));
}

pub(super) fn detect_img_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let compatibility = detection.compatibility?;
    let lower = detection.lower;
    let folder_match = compatibility
        .content
        .image_replacement_folder
        .as_deref()
        .is_some_and(|folder| lower.contains(format!("{folder}/").as_str()));
    let suffix_match = compatibility
        .content
        .image_replacement_suffixes
        .iter()
        .any(|suffix| lower.ends_with(suffix.as_str()));
    if folder_match || suffix_match
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        if let Some(component) = component_for_role("archive-replacement")
        {
            component_paths.insert(component);
        }
        // The package loader injects loose archive replacements from a mod
        // folder into the right archive automatically, so the default is the
        // sandbox root; an archive-named subfolder only pins a specific archive.
        let note = "loose archive replacement files load from the package loader folder; an archive-named subfolder is only needed to pin one archive".to_string();
        notes.insert(note);
        let source_root = top_install_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        let label = loader_target_label("/<mod>");
        let target = component_target_for_role("loader", Some(&label))?;
        return Some(install_candidate_from_detection(
            DetectedInstallTarget { source_root, target },
            size,
            metadata,
        ));
    }
    return None;
}

/// A loose data file the loader reads by name (`handling.cfg`, `vehicles.ide`).
/// Like a loose `.dff`, it loads from the mod's loader folder wherever it
/// sits, so a handling mod shipping a bare `handling.cfg` is installable
/// content, not a manual placement.
pub(super) fn detect_loader_data_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !crate::game_strategies::is_loose_loader_data_file_with(
        detection.uses_folder_loader,
        detection.lower,
    )
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    if let Some(component) = component_for_role("loader-content")
    {
        component_paths.insert(component);
    }
    let mut notes = BTreeSet::new();
    notes.insert("Loose data file; the loader data scanner reads it by name from the mod folder".to_string());
    let metadata = CandidateMetadata { component_paths, notes };
    let label = loader_target_label("/<mod>");
    let target = component_target_for_role("loader", Some(&label))?;
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: top_install_root(detection.path),
            target,
        },
        detection.size,
        metadata,
    ));
}

pub(super) fn detect_script_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let compatibility = detection.compatibility?;
    let lower = detection.lower;
    if compatibility
        .content
        .script_replacement_suffixes
        .iter()
        .any(|suffix| lower.ends_with(suffix.as_str()))
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        if let Some(component) = component_for_role("script-data")
        {
            component_paths.insert(component);
        }
        let note = "Main script replacements conflict heavily with mission/story mods".to_string();
        notes.insert(note);
        let source_root = top_install_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        let label = loader_target_label("/<mod>/data/script");
        let target =
            component_target_for_role("loader", Some(&label))?;
        return Some(install_candidate_from_detection(
            DetectedInstallTarget { source_root, target },
            size,
            metadata,
        ));
    }

    return None;
}

pub(super) fn loader_target_label(suffix: &str) -> String
{
    let folder = crate::declared_names::loader_component_words()
        .first()
        .cloned()
        .unwrap_or_else(|| return "loader".to_string());
    return format!("{folder}{suffix}");
}
