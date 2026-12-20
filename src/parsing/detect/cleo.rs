//! CLEO scripts and the CLEO plugin, module, save and text folders.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, Component, component_root, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, top_install_root, component_rule_matches, component_declared, has_cleo_script_extension};

pub(super) fn detect_cleo_plugin_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let lower = detection.lower;
    if component_rule_matches(lower, &Component::CLEO_PLUGIN)
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::CLEO_PLUGIN);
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
    if component_rule_matches(detection.lower, &Component::CLEO_MODULES)
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::CLEO_MODULES);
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
    if component_rule_matches(detection.lower, &Component::CLEO_SAVES)
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::CLEO_SAVES);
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
    let lower = detection.lower;
    if component_rule_matches(lower, &Component::CLEO_TEXT)
    {
        let notes = BTreeSet::new();
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::CLEO_TEXT);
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
    if !component_declared(&Component::CLEO)
    {
        return None;
    }
    let lower = detection.lower;
    let parts = detection.parts;
    let root_words = cleo_root_words();
    let in_cleo_root = parts
        .first()
        .is_some_and(|part| root_words.iter().any(|word| word.as_str() == *part));
    if in_cleo_root || has_cleo_script_extension(lower)
    {
        let notes = BTreeSet::new();
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::CLEO);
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

fn cleo_root_words() -> Vec<String>
{
    let mut words = Vec::new();
    for rule in crate::settings::component_rules()
    {
        if rule.component != Component::CLEO
        {
            continue;
        }
        for contained in &rule.contains
        {
            let word = contained.trim_matches('/').to_ascii_lowercase();
            if !word.is_empty() && !word.contains('/') && !words.contains(&word)
            {
                words.push(word);
            }
        }
    }
    return words;
}
