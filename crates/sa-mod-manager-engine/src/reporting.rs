mod files;
mod option_tree;
mod quiet;
mod report;

pub use sa_mod_manager_foundation::atomic::{copy_file_atomic, write_bytes_atomic, write_text_atomic};
pub use sa_mod_manager_foundation::byte_sizes::human_bytes;
pub use sa_mod_manager_foundation::datetime::{human_datetime, local_datetime, local_day, unix_of_utc};
pub use sa_mod_manager_foundation::escape::{command_word, escape_value, unix_now};
pub use sa_mod_manager_foundation::escape::{json_escape, unescape_value};
pub use files::{has_extension_equal_to, find_seven_zip, list_matching};
pub use sa_mod_manager_foundation::names::{file_name, normalize_path, absolute_path};
pub use sa_mod_manager_foundation::sentences::as_sentence;
pub use sa_mod_manager_foundation::names::{
    is_documentation_folder_name, is_drive_segment, is_change_log_name, is_legal_document_name,
    is_parenthesized_name, is_readme_name, is_reference_folder_name, is_superseded_folder_name,
    is_system_metadata_name, is_os_metadata_path, is_text_document_name, is_translation_folder_name,
    is_uninstall_path, option_family_root, is_same_game_path, normalize_game_file_path,
    is_contained_relative_path, containing_directory, variant_family_key, file_stem, name_words,
    compact_name, is_path_under_folder,
};
pub use option_tree::option_tree_lines;
pub use quiet::set_quiet;
pub(crate) use quiet::is_quiet;
pub use report::{extract_to_staging, print_report};
pub use sa_mod_manager_foundation::state::{
    MAX_CONTROL_FILE_BYTES, package_id, read_capped, safe_name, safe_profile_name, state_directory,
};
pub(crate) use sa_mod_manager_foundation::state::{
    ensure_store_replaceable, is_in_state_directory, rehome_state_path, same_place_in_state,
    game_root_of_state_path, path_in_state_folder, ascii_only_safe_name, strip_utf8_bom,
};
