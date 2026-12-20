//! CLEO scripts and the CLEO plugin, module, save and text folders.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, Component, component_root, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, top_install_root, has_cleo_script_extension, component_declared};

pub(super) fn detect_cleo_plugin_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !component_declared(&Component::CleoPlugin)
    {
        return None;
    }
    let lower = detection.lower;
    let parts = detection.parts;
    if lower.ends_with(".cleo") || parts.contains(&"cleo_plugins")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::CleoPlugin);
        let note = "CLEO5 plugin module; loads from CLEO/cleo_plugins".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: TargetStrategy::CleoPlugin,
            },
            size,
            metadata,
        ));
    }
    return None;
}

pub(super) fn detect_cleo_modules_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !component_declared(&Component::CleoModules)
    {
        return None;
    }
    let parts = detection.parts;
    if parts.contains(&"cleo_modules")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::CleoModules);
        let note =
            "CLEO script module; loads from CLEO/cleo_modules (the modules: path)".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: TargetStrategy::CleoModules,
            },
            size,
            metadata,
        ));
    }
    return None;
}

pub(super) fn detect_cleo_saves_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !component_declared(&Component::CleoSaves)
    {
        return None;
    }
    let parts = detection.parts;
    if parts.contains(&"cleo_saves")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::CleoSaves);
        let note = "CLEO save data is runtime-generated user data; shipping it in a mod can overwrite the player's own saves".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: TargetStrategy::CleoSaves,
            },
            size,
            metadata,
        ));
    }
    return None;
}

pub(super) fn detect_cleo_text_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !component_declared(&Component::CleoText)
    {
        return None;
    }
    let lower = detection.lower;
    let parts = detection.parts;
    if lower.ends_with(".fxt") || parts.contains(&"cleo_text")
    {
        let notes = BTreeSet::new();
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::CleoText);
        let source_root = top_install_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: TargetStrategy::CleoText,
            },
            size,
            metadata,
        ));
    }
    return None;
}

pub(super) fn detect_cleo_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !component_declared(&Component::Cleo)
    {
        return None;
    }
    let lower = detection.lower;
    let parts = detection.parts;
    if parts.first() == Some(&"cleo") || has_cleo_script_extension(lower)
    {
        let notes = BTreeSet::new();
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::Cleo);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: TargetStrategy::Cleo,
            },
            size,
            metadata,
        ));
    }
    return None;
}
