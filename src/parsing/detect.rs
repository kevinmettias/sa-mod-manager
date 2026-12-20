use crate::prelude::*;

mod plugins;
mod modloader;
mod cleo;
mod data_replacements;
mod loose_overrides;
mod game_directories;
mod option_groups;
mod candidate_assembly;

use self::plugins::{
    detect_asi_candidate, detect_loader_proxy_candidate, detect_plugin_config_candidate, detect_scripts_candidate,
};
use self::modloader::detect_modloader_candidate;
use self::cleo::{
    detect_cleo_candidate, detect_cleo_modules_candidate, detect_cleo_plugin_candidate, detect_cleo_saves_candidate,
    detect_cleo_text_candidate,
};
use self::data_replacements::{
    detect_archive_file_candidate, detect_img_candidate, detect_loader_data_candidate, detect_script_candidate,
};
use self::loose_overrides::{detect_loose_content_candidate, detect_loose_overlay_candidate};
use self::game_directories::detect_game_directory_candidate;
pub(crate) use self::option_groups::{detect_option_group, is_conditional_folder_name};
use self::candidate_assembly::{DetectedInstallTarget, component_root, install_candidate_from_detection, top_install_root};

/// A detection drops two wrapper path parts.
const DETECTION_OFFSET: usize = 2;

/// Whether loaded package component rules for `component` recognize `lower`.
pub(super) fn component_rule_matches(lower: &str, component: &Component) -> bool
{
    return crate::parsing::component_rule_matches(lower, component);
}

/// Whether a loaded package declares recognition rules for `component`.
pub(super) fn component_declared(component: &Component) -> bool
{
    return crate::settings::component_rules()
        .iter()
        .any(|rule| &rule.component == component);
}

#[cfg(test)]
fn package_for_game(game_id: &str) -> Option<crate::capabilities::package_store::LoadedPackage>
{
    let roots = crate::capabilities::platform_package_roots().ok()?;
    let packages = crate::capabilities::load_packages(&roots).ok()?;
    let game = GameId::parse(game_id).ok()?;
    for record in packages.records()
    {
        let crate::capabilities::PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if package.game == game
        {
            return packages.resolved(&record.id);
        }
    }
    return None;
}

#[cfg(test)]
pub(crate) fn detect_install_candidate(
    path: &str,
    size: u64,
    game_id: Option<&str>,
) -> Option<InstallCandidate>
{
    return detect_install_candidate_with_rules(path, size, game_id, None);
}

#[cfg(test)]
pub(crate) fn detect_install_candidate_with_rules(
    path: &str,
    size: u64,
    game_id: Option<&str>,
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
) -> Option<InstallCandidate>
{
    let package = game_id.and_then(package_for_game);
    let compatibility = compatibility
        .or_else(|| package.as_ref().and_then(|package| package.compatibility.as_ref()));
    let uses_modloader_runtime = package
        .as_ref()
        .and_then(|package| package.metadata.as_ref())
        .and_then(|metadata| metadata.modloader_runtime)
        .unwrap_or(false);
    let package_directories = package
        .as_ref()
        .and_then(|package| package.placement.as_ref())
        .map(|placement| placement.game_directories.clone())
        .unwrap_or_default();
    return detect_install_candidate_with_context(
        path,
        size,
        compatibility,
        uses_modloader_runtime,
        &package_directories,
    );
}

pub(crate) fn detect_install_candidate_with_context(
    path: &str,
    size: u64,
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
    uses_modloader_runtime: bool,
    game_directories: &[String],
) -> Option<InstallCandidate>
{
    let lower = path.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    if parts.is_empty()
    {
        return None;
    }

    let original_parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let detection = CandidateDetection {
        path,
        lower: &lower,
        parts: &parts,
        original_parts: &original_parts,
        size,
        compatibility,
        uses_modloader_runtime,
        game_directories,
    };
    // The runtime layer is checked first: `modloader.asi` is the loader an ASI
    // loader must find at the game root, not content for the `modloader/` tree
    // it creates. Nested mod ASIs are not named `modloader.asi`, so they still
    // route to loader content below.
    let mut candidate = detect_loader_proxy_candidate(&detection)
        .or_else(|| detect_modloader_candidate(&detection))
        .or_else(|| detect_cleo_plugin_candidate(&detection))
        .or_else(|| detect_cleo_modules_candidate(&detection))
        .or_else(|| detect_cleo_saves_candidate(&detection))
        .or_else(|| detect_cleo_text_candidate(&detection))
        .or_else(|| detect_cleo_candidate(&detection))
        .or_else(|| detect_asi_candidate(&detection))
        .or_else(|| detect_scripts_candidate(&detection))
        .or_else(|| detect_archive_file_candidate(&detection))
        .or_else(|| detect_plugin_config_candidate(&detection))
        .or_else(|| detect_loose_content_candidate(&detection))
        .or_else(|| detect_game_directory_candidate(&detection))
        .or_else(|| detect_loose_overlay_candidate(&detection))
        .or_else(|| detect_img_candidate(&detection))
        .or_else(|| detect_loader_data_candidate(&detection))
        .or_else(|| detect_script_candidate(&detection))?;
    // Recorded here, once, so every detector contributes its file to the
    // candidate without each constructor repeating the plumbing.
    candidate.file_paths.push(path.to_string());
    return Some(candidate);
}

#[cfg(test)]
mod tests;
