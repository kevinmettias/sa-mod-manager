//! Classifies package entries into install candidates, option groups and plugin-config placements.

use crate::prelude::{
    BTreeMap, BTreeSet, CandidateRootKey, Component, EntryClassificationState, InstallCandidate, PackageEntry,
    PackageReport, Path, classify_component, classify_context, classify_risk, detect_install_candidate_with_context,
    detect_option_group, file_name, has_script_extension, is_conditional_folder_name,
    is_documentation_path, is_legal_document_name, is_package_reads_in_process, is_parenthesized_name, is_readme_name,
    is_text_document_name, is_translation_folder_name, is_uninstall_path, normalize_path, option_family_root,
    read_package_text_file, variant_family_key,
};
use super::{is_path_under_source, package_folder_paths};

mod document_probe;
mod install_candidates;
mod option_groups;
mod translation_containers;
mod overlay_order;
mod plugin_configs;
mod loader_distribution;
mod architecture_builds;
mod identical_payloads;

pub(super) use self::document_probe::{
    README_PROBE_LIMIT, README_PROBE_LIMIT_ARCHIVE, is_document_declaring_installation, should_probe_document,
};
pub(super) use self::install_candidates::{classify_package_entry, merge_install_candidate};
pub(super) use self::option_groups::{
    MIN_EFFECTIVE, mark_edition_option_families, mark_named_option_folders, mark_replace_only_delivery_hint,
    mark_shared_payload_options, mark_variant_option_groups,
};
pub(super) use self::translation_containers::split_translation_container_candidates;
pub(super) use self::overlay_order::order_overlay_candidates;
pub(crate) use self::plugin_configs::{plugin_config_stem, plugin_stem};
pub(super) use self::plugin_configs::mark_plugin_config_siblings;
pub(super) use self::loader_distribution::mark_loader_distribution;
pub(super) use self::architecture_builds::release_own_architecture_build;
pub(super) use self::identical_payloads::mark_identical_payload_siblings;

pub(super) fn classify_entries(report: &mut PackageReport, context: &crate::game::GameContext)
{
    let mut roots: BTreeMap<CandidateRootKey, InstallCandidate> = BTreeMap::new();
    let mut state = EntryClassificationState::default();
    let uses_folder_loader = context.has_folder_loader();
    let game_directories = context
        .placement_spec()
        .map(|spec| spec.game_directories.clone())
        .unwrap_or_default();
    let readme_asset_folders = context
        .placement_spec()
        .map(|spec| spec.readme_asset_folders.clone())
        .unwrap_or_default();
    let package_components = context.component_rules();
    let package_executables = context.package_executables();
    let plugins = context
        .plugins_spec()
        .map(|spec| spec.plugins.as_slice())
        .unwrap_or(&[]);

    let mut probes_left = if is_package_reads_in_process(&report.package)
    {
        README_PROBE_LIMIT
    }
    else
    {
        README_PROBE_LIMIT_ARCHIVE
    };
    let mut promoted_readmes: Vec<String> = Vec::new();
    for entry in &report.entries
    {
        if should_probe_document(entry, &mut probes_left)
            && is_document_declaring_installation(&report.package, &entry.path)
        {
            promoted_readmes.push(entry.path.clone());
        }
        classify_package_entry(
            entry,
            &mut roots,
            &mut state,
            &package_components,
            plugins,
            &context.root,
            context.compatibility(),
            uses_folder_loader,
            &game_directories,
            &package_executables,
        );
    }
    // Instruction documents found by content go first: they are the documents
    // that say how to install, and the readme sample below is bounded.
    let mut readmes = promoted_readmes;
    for path in state.readmes
    {
        if !readmes.contains(&path)
        {
            readmes.push(path);
        }
    }
    state.readmes = readmes;
    let folder_loader_layout = crate::workspace::folder_loader_layout(&context.root);
    mark_loader_distribution(&mut roots, &report.entries, folder_loader_layout.as_ref());
    mark_plugin_config_siblings(&mut roots, &report.entries, &readme_asset_folders);
    mark_named_option_folders(&report.entries, &mut state);
    let install_mode_words = context
        .compatibility()
        .map(|compatibility| return compatibility.content.install_mode_words.as_slice())
        .unwrap_or(&[]);
    mark_variant_option_groups(&report.entries, install_mode_words, &mut state);
    mark_replace_only_delivery_hint(
        &report.entries,
        context.compatibility(),
        &mut state,
    );
    split_translation_container_candidates(&report.entries, &mut roots, &mut state);
    let variant_refs: Vec<&str> = context
        .compatibility()
        .map(|compatibility| {
            compatibility
                .content
                .variant_folders
                .iter()
                .map(String::as_str)
                .collect()
        })
        .unwrap_or_default();
    mark_edition_option_families(&report.entries, &variant_refs, &mut state);
    mark_shared_payload_options(&roots, &variant_refs, install_mode_words, &mut state);
    mark_identical_payload_siblings(&report.entries, uses_folder_loader, &mut state);
    release_own_architecture_build(context.compatibility(), &mut state);
    let preset_choices = crate::planning::graphics_overlay::mark_graphics_overlay_root_files(&report.entries, &mut roots);
    state.option_roots.extend(preset_choices);

    report.readmes = state.readmes;
    report.component_paths = state.component_paths;
    report.context_hints = state.context_hints;
    report.risks = state.risks;
    report.install_candidates = roots.into_values().collect();
    report.option_groups = state.option_roots.into_iter().collect();
}
