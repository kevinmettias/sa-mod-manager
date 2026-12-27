//! Mod library actions: choosing and importing packages, readme proposals, removal and export, per-mod annotations and display metadata, the mod details window and compatibility verdicts.

use super::{PathBuf, game_executable_path, clear_archive_password, set_archive_password, CommandOptions, BTreeSet, acquire_run_lock, import_package_with_options, OptionSelection, RootRefresh, analyze_package_with_options, AnalyzeOptions, import_mod_id, set_mod_config_review, Path, PackageReport, AppError, import_vortex_downloads, VortexImportOptions, state_directory, ReadmeInstruction, ReadmeAction, ModRemoval, remove_mod, LibraryRetention, safe_name, export_wrap, ToolPackageExportRequest, export_tool_package, set_mod_display_override, ModDisplayOverride, write_mod_meta, are_names_outdated, backfill_display_metadata, refresh_display_metadata, DisplayRefreshOptions, list_profile_assets, AssetFilter, BTreeMap, collect_manual_step_collisions, ModInstallRootJson, update_mod_config_install_root, collect_files_recursive, is_readme_name, read_capped, MAX_CONTROL_FILE_BYTES, path_from_package_root, normalize_path, read_mod_config_json, apply_readme_compat_heuristic, set_mod_game_compatibility};

mod package_selection;
mod package_import;
mod readme_proposals;
mod removal;
mod package_export;
mod annotations;
mod display_metadata;
mod mod_details;
mod compat_verdicts;

pub(super) use self::readme_proposals::readme_proposals_from_report;
#[cfg(test)]
pub(super) use self::readme_proposals::readme_proposal_from_instruction;
pub(crate) use self::annotations::ModCategoryToggle;
pub(super) use self::mod_details::validate_install_root;
