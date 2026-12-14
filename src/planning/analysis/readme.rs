//! Reads a package's readmes into documents, install instructions, install options and insights.

use crate::prelude::{
    AppError, BTreeMap, BTreeSet, Component, GameAdapterId, GameInstall, InstallCandidate, ManualPayload, PackageEntry,
    PackageReport, Path, ReadmeAction, ReadmeDocument, ReadmeInsight, ReadmeInsightKind, ReadmeInstruction,
    compact_name, discover_install_at, document_text, file_name, file_stem, has_conflict_marker, is_change_log_name,
    is_documentation_path, is_drive_segment, is_path_under_folder, is_uninstall_path, name_words, normalize_path,
    read_package_text_file,
};
use super::{package_folder_paths, is_path_under_source};

// the macro expands to one typed call or expression, so the type checker still checks the arguments at the call site
macro_rules! readme_insight {
    ($kind:expr, $title:expr, $detail:expr, $meta:expr $(,)?) => {
        build_readme_insight(
            $kind,
            ReadmeInsightText {
                title: $title,
                detail: $detail,
            },
            $meta,
        )
    };
}

mod documents;
mod instructions;
mod line_context;
mod line_instruction;
mod instruction_draft;
mod multi_source;
mod named_sources;
mod quoted_names;
mod destination_phrases;
mod runtime_steps;
mod line_normalization;
mod step_headers;
mod source_inference;
mod target_inference;
mod loader_folder_mentions;
mod game_root_mentions;
mod install_cues;
mod localized_cues;
mod requirements;
mod load_order_phrases;
mod line_matching;
mod install_options;
mod archive_destinations;
mod manual_payloads;
mod loader_veto;
mod author_placement;
mod insights;
mod choice_table;
mod language_packs;
mod layout_templates;

pub(super) use self::documents::{collect_readme_documents, is_change_log_document};
#[cfg(test)]
pub(super) use self::documents::has_readme_injectable_table;
pub(super) use self::instructions::collect_readme_instructions;
pub(super) use self::line_context::{
    ReadmeContextParts, ReadmeLineContext, ReadmeLineInputs, combined_readme_context, readme_line_contexts,
    readme_local_context,
};
pub(super) use self::line_instruction::{CLEO_TEXT_CONFIDENCE, MATCH_CONFIDENCE_STEP, readme_instruction_from_line};
pub(super) use self::instruction_draft::{
    ConfidenceScore, CopyInstructionScoreInput, ReadmeInstructionContext, ReadmeInstructionDraft,
    copy_instruction_score, readme_instruction, review_only_instruction,
};
pub(super) use self::multi_source::{MATCH_MIN_ITEMS, MultiSource, readme_multi_folder_instructions};
pub(super) use self::named_sources::{
    is_origin_of_named_folder, listed_folder_source, mirrored_destination_source, package_sources_named_in_line,
    push_named_file, push_named_folder, with_other_named_files,
};
pub(super) use self::quoted_names::{
    installer_package_named_in_text, path_component_words, quoted_file_source, quoted_folder_names_in_text,
    quoted_folder_source, quoted_source_names_in_text, quoted_spans_in_text,
};
pub(crate) use self::quoted_names::quoted_file_names_in_text;
pub(super) use self::destination_phrases::{
    DESTINATION_MARKERS, is_after_destination_preposition, line_named_source, line_payload, line_stated_target,
};
pub(super) use self::runtime_steps::runtime_step_requirement;
pub(super) use self::line_normalization::{normalize_readme_line, strip_url_words};
pub(super) use self::step_headers::{
    navigated_folder_destination, opened_archive_destination, relative_game_target, step_folder_target,
};
pub(super) use self::source_inference::{
    infer_source_from_line, infer_source_from_target_and_contents, is_target_naming_folder, package_source_candidates,
    readme_folder, source_containing_named_file, source_parent,
};
pub(super) use self::target_inference::{asset_folders_named_in_line, infer_target_from_line};
pub(super) use self::loader_folder_mentions::{
    cleo_subfolder_mention, has_cleo_mention, has_modloader_mention, has_plugins_folder_mention, has_sa_modloader_name,
    has_scripts_folder_mention,
};
pub(super) use self::game_root_mentions::{has_game_root_mention, has_install_folder_name, install_root_aliases};
#[cfg(test)]
pub(super) use self::game_root_mentions::game_name_aliases;
pub(super) use self::install_cues::{
    has_alternative_list_instruction, has_generic_install_guidance, has_install_verb, has_optional_marker,
    has_runnable_installer_name, has_skip_install_marker, is_install_section_heading, is_readme_section_heading,
};
pub(super) use self::localized_cues::{
    has_cyrillic_install_verb, has_localized_conditional_offer, localized_optional_start,
};
pub(super) use self::requirements::{
    has_negated_requirement, has_requirement, inherited_conflict_instruction, requirement_target_from_line,
};
pub(crate) use self::requirements::{has_incompatibility_declaration, paragraph_incompatibility_clause};
pub(super) use self::load_order_phrases::{has_load_after_marker, has_load_before_marker};
#[cfg(test)]
pub(crate) use self::load_order_phrases::{load_after_target_from_line, load_before_target_from_line};
pub(crate) use self::load_order_phrases::{load_after_target_from_contexts, load_before_target_from_contexts};
pub(super) use self::line_matching::{
    LineNeedle, LinePath, has_line_path, has_line_phrase, has_line_token, has_name_mention, has_named_file_in_folder,
    trim_name_edges,
};
pub(super) use self::install_options::{add_readme_install_options, is_source_of_another_option};
#[cfg(test)]
pub(super) use self::install_options::is_candidate_ancestor;
pub(super) use self::archive_destinations::{
    archive_destination_token, archive_target_path, attach_readme_archive_destinations,
};
pub(super) use self::manual_payloads::{
    MATCH_MIN_MEMBERS, attach_readme_payload_evidence, mark_manual_payload_choice_groups,
};
pub(super) use self::loader_veto::{apply_readme_placement_vetoes, is_loader_ruled_out};
pub(super) use self::author_placement::{apply_readme_author_sources, apply_readme_placement_instructions};
#[cfg(test)]
pub(super) use self::author_placement::README_PLACEMENT_TARGET_STRATEGY;
pub(super) use self::insights::{
    BASIC_COPY_PROPOSAL_CONFIDENCE, ReadmeInsightMeta, ReadmeInsightText, build_readme_insight, collect_readme_insights,
};
pub(super) use self::choice_table::{add_readme_choice_insights, has_choice_marker_mention};
pub(super) use self::language_packs::{LANGUAGE_PACK_MAX_CONFIDENCE, add_language_insights};
pub(super) use self::layout_templates::add_layout_insights;
#[cfg(test)]
pub(super) use self::layout_templates::is_streaming_nodes;
