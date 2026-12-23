mod atomic;
mod byte_sizes;
mod datetime;
mod escape;
mod files;
mod names;
mod option_tree;
mod quiet;
mod report;
mod state;

pub(crate) use atomic::{copy_file_atomic, write_bytes_atomic, write_text_atomic};
pub(crate) use byte_sizes::human_bytes;
pub(crate) use datetime::human_datetime;
pub(crate) use escape::{command_word, escape_value, json_escape, unescape_value, unix_now};
pub(crate) use files::{has_extension_equal_to, find_seven_zip, list_matching};
pub(crate) use names::{
    file_name, is_documentation_folder_name, is_drive_segment,
    is_change_log_name, is_legal_document_name, is_parenthesized_name, is_readme_name, is_reference_folder_name,
    is_superseded_folder_name, is_system_metadata_name, is_os_metadata_path, is_text_document_name,
    is_translation_folder_name, is_uninstall_path, normalize_path, option_family_root,
    is_same_game_path, normalize_game_file_path, is_contained_relative_path, absolute_path, containing_directory, variant_family_key, file_stem, name_words,
    compact_name,
    is_path_under_folder,
};
pub(crate) use option_tree::option_tree_lines;
pub(crate) use quiet::{is_quiet, set_quiet};
pub(crate) use report::{extract_to_staging, print_report};
pub(crate) use state::{
    MAX_CONTROL_FILE_BYTES, ensure_store_replaceable, is_in_state_directory, package_id,
    rehome_state_path, same_place_in_state, game_root_of_state_path, path_in_state_folder,
    ascii_only_safe_name, read_capped, safe_name, safe_profile_name, state_directory, strip_utf8_bom,
};
