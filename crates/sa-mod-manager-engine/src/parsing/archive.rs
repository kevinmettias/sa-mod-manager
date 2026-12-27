use crate::prelude::*;

mod nested_unpacking;
mod deployed_analysis;
mod os_metadata;
mod file_tree;
mod entry_reading;
mod zip_entries;
mod zip_extraction;
mod seven_zip_extraction;
mod seven_zip_preflight;
mod seven_zip_errors;
mod entry_path_safety;
mod extract_budget;
mod backend_selection;

pub use self::nested_unpacking::is_nested_archive_entry;
use self::nested_unpacking::extract_nested_archives;
pub use self::deployed_analysis::deployed_package_report;
pub(crate) use self::os_metadata::strip_os_metadata;
pub use self::file_tree::collect_files_recursive;
pub(crate) use self::file_tree::{collect_files_following_links, copy_tree_contents};
pub(crate) use self::entry_reading::{extract_archive_entry_to_file, read_package_bytes_file, read_package_text_file};
pub(crate) use self::zip_entries::list_archive_entries_native;
use self::zip_entries::{open_zip, zip_entry_error, zip_entry_index, zip_entry_name};
use self::zip_extraction::extract_zip_to_directory;
use self::seven_zip_extraction::extract_with_seven_zip;
use self::seven_zip_preflight::seven_zip_preflight;
pub(crate) use self::seven_zip_errors::{list_archive_failed_error_detail, missing_7zip_error_for_package};
use self::seven_zip_errors::seven_zip_extract_error;
pub(crate) use sa_mod_manager_foundation::package_path::entry_name_hazard;
use self::entry_path_safety::{enclosed_entry_path, ensure_contained_entry, validate_archive_entry_paths};
pub(crate) use self::extract_budget::ExtractBudget;
use self::extract_budget::{MAX_EXTRACT_ENTRIES, archive_too_large_error, too_many_entries_error};
pub(crate) use self::backend_selection::is_package_reads_in_process;
use self::backend_selection::{ArchiveBackend, archive_backend, is_native_zip_supported, package_extension};

pub fn extract_archive_to_named_staging(
    package: &Path,
    game_root: &Path,
    package_id: &str,
) -> Result<PathBuf, AppError>
{
    // The id names one folder under staging/, which is deleted and refilled
    // below. It is read from a mod's mod.json, so a hand-edited `..` would
    // otherwise clear the whole state folder, and `../..` the game folder.
    let mut components = Path::new(package_id).components();
    let single_folder = matches!(components.next(), Some(std::path::Component::Normal(_)))
        && components.next().is_none();
    if !single_folder
    {
        return Err(AppError::Usage(format!(
            "mod id `{package_id}` is not a plain folder name; refusing to stage it"
        )));
    }
    let target = state_directory(game_root).join("staging").join(package_id);
    // Reused, per-package staging path: clear any prior extraction first so stale
    // files from an earlier (possibly different) version of this package cannot
    // linger and mix into the fresh contents. Import uses unique dirs instead, so
    // only this named-staging path needs the reset.
    if target.exists()
    {
        fs::remove_dir_all(&target)
            .with_context(|| format!("clear staging directory {}", target.display()))?;
    }
    extract_archive_to_directory(package, &target)?;
    return Ok(target);
}

pub(crate) fn extract_archive_to_directory(package: &Path, target: &Path) -> Result<(), AppError>
{
    let mut budget = ExtractBudget::new();
    extract_archive_raw(package, target, &mut budget)?;
    // Unpack archives nested inside the package so their contents can be
    // classified and installed instead of being treated as opaque files.
    // Bounded by MAX_NESTED_DEPTH and the shared extraction budget.
    extract_nested_archives(target, &mut budget)?;
    return strip_os_metadata(target);
}

/// Unpack an archive whose files are used as they are: an archive inside it
/// stays one. The path checks and size limits are those of every extraction.
pub(crate) fn unpack_archive_as_shipped(package: &Path, target: &Path) -> Result<(), AppError>
{
    extract_archive_raw(package, target, &mut ExtractBudget::new())?;
    return strip_os_metadata(target);
}

fn extract_archive_raw(
    package: &Path,
    target: &Path,
    budget: &mut ExtractBudget,
) -> Result<(), AppError>
{
    return match archive_backend(package)
    {
        ArchiveBackend::NativeZip => extract_zip_to_directory(package, target, budget),
        ArchiveBackend::SevenZip => extract_with_seven_zip(package, target, budget),
    };
}

#[cfg(test)]
mod tests;
