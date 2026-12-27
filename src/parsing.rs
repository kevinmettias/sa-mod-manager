mod archive;
mod classify;
mod code_page;
mod config;
mod detect;
mod documents;
mod loot;
mod manifest;
mod manual_payloads;
mod package_metadata;
mod path;
mod readme_markers;
mod text_diff;
mod text_encoding;
mod version;

pub(crate) use archive::{
    ExtractBudget, collect_files_following_links, collect_files_recursive, copy_tree_contents, deployed_package_report,
    extract_archive_entry_to_file,
    extract_archive_to_directory, extract_archive_to_named_staging, is_nested_archive_entry,
    list_archive_entries_native, list_archive_failed_error_detail, missing_7zip_error_for_package,
    is_package_reads_in_process, read_package_bytes_file, read_package_text_file,
    strip_os_metadata, unpack_archive_as_shipped,
};
pub(crate) use classify::{classify_component, classify_context, classify_risk, component_for_role, component_rule_matches, component_rule_matches_role, component_routing_strategy, component_routing_strategy_for_role, is_component_rule_match, target_routes_through_loader};
pub(crate) use config::{read_mod_config_json, read_mod_config_value, read_profile_json};
#[cfg(test)]
pub(crate) use detect::{detect_install_candidate, detect_install_candidate_with_rules};
pub(crate) use detect::{
    detect_install_candidate_with_context,
    detect_option_group, is_conditional_folder_name, routed_component_candidate,
};
pub(crate) use documents::document_text;
pub(crate) use loot::{
    LootGroupRule, LootRules, merge_loot_rules, parse_loot_rules,
};
#[cfg(test)]
pub(crate) use loot::LootPluginRule; // facade-alias: allow: the child module names the general type; the alias is the package-qualified public name this facade publishes
pub(crate) use manifest::write_package_manifest;
pub(crate) use package_metadata::{
    collect_package_metadata, has_requirement_declaration, ecosystem_platform_dependencies,
};
pub(crate) use readme_markers::{has_conflict_marker, is_conditional_conflict_advice};
pub(crate) use manual_payloads::{
    collect_manual_payloads, collect_manual_payloads_for_context, is_documentation_path,
    recovered_manual_payloads, synthesize_unrecognized_payloads,
};
pub(crate) use path::{
    backup_relative_for_destination, ensure_destination_allowed, ensure_no_reparse_points,
    find_reparse_points, path_from_package_root,
};
pub(crate) use text_diff::{
    LineAt, LinePair, comparable_setting_value, config_lines_unique_to, lines_unique_to,
    pair_lines_by_key, section_header_name,
};
pub(crate) use code_page::{OEM_CODE_PAGE, decode_code_page, decode_document_text};
pub(crate) use text_encoding::{
    TextEncoding, decode_text_with_encoding, encode_text_strict,
    read_text_any_encoding, read_text_any_encoding_capped, read_text_keeping_lines,
};
pub(crate) use version::{
    VersionRelation, VersionScheme, infer_version_scheme, version_relation,
    version_satisfies, version_scheme_from_label,
};
