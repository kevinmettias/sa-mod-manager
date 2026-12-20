//! Loader proxy DLLs, ASI plugins, ScriptHookDotNet scripts and the plugin configs that sit beside them.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, Component, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, component_root, component_declared};

/// A loader or proxy DLL shipped at the package root is the runtime layer, not
/// mod content. Surfacing it as its own candidate (target strategy "game root"
/// => bootstrap kind) keeps it out of ordinary materialization while still
/// reporting that the package needs an explicit bootstrap step.
pub(super) fn detect_loader_proxy_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let [name] = detection.parts else {
        return None;
    };
    if !crate::constants::is_loader_proxy_file_name(name)
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::Asi);
    let mut notes = BTreeSet::new();
    notes.insert(
        "Loader/proxy runtime file is part of the game runtime; install it only as an explicit bootstrap step"
            .to_string(),
    );
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: detection.path,
            target: TargetStrategy::GameRoot,
        },
        detection.size,
        metadata,
    ));
}

pub(super) fn detect_asi_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !component_declared(&Component::Asi)
    {
        return None;
    }
    let lower = detection.lower;
    if lower.ends_with(".asi")
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::Asi);
        // Mod Loader's std.asi loads .asi/.cleo/.dll (and CLEO scripts) straight
        // from a mod folder, so an ASI can live in the game root beside a loader,
        // or self-contained inside a modloader/<mod> sandbox.
        let note = "ASI loads from the game root (with an ASI loader) or directly from a modloader/<mod> folder via Mod Loader's std.asi".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: TargetStrategy::GameRootOrModLoader,
            },
            size,
            metadata,
        ));
    }
    return None;
}

/// ScriptHookDotNet scripts (`MyScript.net.dll`) load from the game's script
/// folder, not from beside the executable; they are a single-file candidate so
/// the plan can route them there.
pub(super) fn detect_scripts_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    if !component_declared(&Component::Scripts)
    {
        return None;
    }
    if !detection.lower.ends_with(".net.dll")
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    component_paths.insert(Component::Scripts);
    let mut notes = BTreeSet::new();
    notes.insert(
        "ScriptHookDotNet script (.net.dll) loads from the scripts/ folder".to_string(),
    );
    let source_root = component_root(detection.path);
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root,
            target: TargetStrategy::ScriptsFolder,
        },
        detection.size,
        metadata,
    ));
}

pub(super) fn detect_plugin_config_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let compatibility = detection.compatibility?;
    let lower = detection.lower;
    if lower.ends_with(".ini") && is_plugin_config_candidate(lower, compatibility)
    {
        let path = detection.path;
        let size = detection.size;
        let mut component_paths = BTreeSet::new();
        let mut notes = BTreeSet::new();
        component_paths.insert(Component::Asi);
        let note = "Config file should stay beside its matching ASI/plugin".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        return Some(install_candidate_from_detection(
            DetectedInstallTarget {
                source_root,
                target: TargetStrategy::SameAsPlugin,
            },
            size,
            metadata,
        ));
    }
    return None;
}

pub(super) fn is_plugin_config_candidate(
    lower: &str,
    compatibility: &crate::capabilities::package_store::CompatibilitySpec,
) -> bool
{
    return compatibility
        .content
        .plugin_config_names
        .iter()
        .any(|name| lower.contains(name.as_str()));
}
