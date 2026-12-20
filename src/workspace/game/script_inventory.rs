//! The ASI and CLEO inventory `inspect-game` prints for a GTA SA folder.

use super::{PathBuf, Path, collect_files_recursive, cleo_script_extensions, has_extension_equal_to, blacklisted_plugin_paths, detect_cleo_runtime, CleoRuntime, BTreeSet, plugin_stem_lower, list_matching, fs, collect_text_key_conflicts, AppError, collect_cleo_scripts, collect_cleo_plugins};
use super::cleo_runtime::{cleo_layout, CleoLayout};

mod root_asi_files;
mod cleo_scripts;
mod cleo_plugins;
mod cleo_modules;
mod cleo_saves;
mod content_validation;
mod script_dependencies;
mod text_key_conflicts;
mod cleo_config;
mod cleo_log;

pub(super) use self::root_asi_files::print_root_asi_files;
pub(super) use self::cleo_scripts::{print_cleo_scripts, print_cleo_subfolder_scripts};
pub(super) use self::cleo_plugins::{print_cleo_blacklisted_plugins, print_cleo_bundled_plugin_checklist, print_cleo_plugins};
pub(super) use self::cleo_modules::print_cleo_modules;
pub(super) use self::cleo_saves::print_cleo_saves;
pub(super) use self::content_validation::print_cleo_content_validation;
pub(super) use self::script_dependencies::print_cleo_script_dependencies;
pub(super) use self::text_key_conflicts::print_text_key_conflicts;
pub(super) use self::cleo_config::print_cleo_config;
pub(super) use self::cleo_log::print_cleo_log_diagnostics;
#[cfg(test)]
pub(super) use self::cleo_scripts::cleo_script_version;
#[cfg(test)]
pub(super) use self::cleo_plugins::{BUNDLED_CLEO5_PLUGINS, bundled_plugin_status};
#[cfg(test)]
pub(super) use self::cleo_modules::{SAMPLE_SRTTR_FILE, is_cleo_module};
#[cfg(test)]
pub(super) use self::content_validation::is_pe_image;

pub(super) fn print_game_script_inventory(game_root: &Path) -> Result<(), AppError>
{
    let asi_files = list_matching(game_root, |path| has_extension_equal_to(path, "asi"))?;
    let cleo_scripts = collect_cleo_scripts(game_root);
    let cleo_plugins = collect_cleo_plugins(game_root);

    println!();
    print_root_asi_files(asi_files);
    print_cleo_scripts(&cleo_scripts);
    print_cleo_subfolder_scripts(game_root);
    print_cleo_plugins(game_root, &cleo_plugins);
    print_cleo_blacklisted_plugins(game_root, &cleo_plugins);
    print_cleo_modules(game_root);
    print_cleo_saves(game_root);
    print_cleo_bundled_plugin_checklist(game_root, &cleo_plugins);
    print_cleo_content_validation(&cleo_scripts, &cleo_plugins);
    print_text_key_conflicts(game_root);
    print_cleo_script_dependencies(game_root, &cleo_scripts, &cleo_plugins);
    print_cleo_config(game_root);
    print_cleo_log_diagnostics(game_root);

    return Ok(());
}
