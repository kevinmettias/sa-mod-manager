//! Loader proxy DLLs and plugin configs that sit beside their plugin. Routed
//! component families (ASI plugins, scripts, CLEO) come from package component
//! rules through the generic routed-component detector.
use crate::prelude::TargetStrategy;

use super::{CandidateDetection, InstallCandidate, BTreeSet, CandidateMetadata, install_candidate_from_detection, DetectedInstallTarget, component_root};
use super::candidate_assembly::{component_for_role, component_target_for_role};

/// A loader or proxy DLL shipped at the package root is the runtime layer, not
/// mod content. Surfacing it as its own candidate (target strategy "game root"
/// => bootstrap kind) keeps it out of ordinary materialization while still
/// reporting that the package needs an explicit bootstrap step.
pub(super) fn detect_loader_proxy_candidate(detection: &CandidateDetection) -> Option<InstallCandidate>
{
    let [name] = detection.parts else {
        return None;
    };
    if !crate::declared_names::is_loader_proxy_file_name(name)
    {
        return None;
    }
    let mut component_paths = BTreeSet::new();
    if let Some(component) = component_for_role("plugin")
    {
        component_paths.insert(component);
    }
    let mut notes = BTreeSet::new();
    notes.insert(
        "Loader/proxy runtime file is part of the game runtime; install it only as an explicit bootstrap step"
            .to_string(),
    );
    let metadata = CandidateMetadata { component_paths, notes };
    return Some(install_candidate_from_detection(
        DetectedInstallTarget {
            source_root: detection.path,
            target: TargetStrategy::GAME_ROOT,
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
        if let Some(component) = component_for_role("plugin")
        {
            component_paths.insert(component);
        }
        let note = "Config file should stay beside its matching ASI/plugin".to_string();
        notes.insert(note);
        let source_root = component_root(path);
        let metadata = CandidateMetadata { component_paths, notes };
        let target = component_target_for_role("plugin", Some("same target as plugin"))
            .unwrap_or(TargetStrategy::SAME_AS_PLUGIN);
        return Some(install_candidate_from_detection(
            DetectedInstallTarget { source_root, target },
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
