mod paths;
mod spelling;
mod documents;
mod uninstall;
mod os_metadata;
mod folder_roles;
mod variant_families;

pub(crate) use self::paths::{
    absolute_path, containing_directory, file_name, file_stem, is_contained_relative_path, is_drive_segment, is_path_under_folder,
    is_same_game_path, normalize_game_file_path, normalize_path,
};
pub(crate) use self::spelling::{compact_name, is_parenthesized_name, name_words};
pub(crate) use self::documents::{is_change_log_name, is_legal_document_name, is_readme_name, is_text_document_name};
pub(crate) use self::uninstall::is_uninstall_path;
pub(crate) use self::os_metadata::{is_os_metadata_path, is_system_metadata_name};
pub(crate) use self::folder_roles::{
    is_documentation_folder_name, is_reference_folder_name, is_superseded_folder_name, is_translation_folder_name,
};
pub(crate) use self::variant_families::{option_family_root, variant_family_key};

#[cfg(test)]
mod tests;
