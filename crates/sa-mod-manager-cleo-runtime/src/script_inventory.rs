//! The ASI and CLEO inventory `inspect-game` prints for a GTA SA folder.

use crate::{
    CleoLayout, collect_cleo_plugins, collect_cleo_scripts, has_extension_equal_to, list_matching,
};
use std::path::Path;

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

use self::root_asi_files::print_root_asi_files;
use self::cleo_scripts::{print_cleo_scripts, print_cleo_subfolder_scripts};
use self::cleo_plugins::{print_cleo_blacklisted_plugins, print_cleo_bundled_plugin_checklist, print_cleo_plugins};
use self::cleo_modules::print_cleo_modules;
use self::cleo_saves::print_cleo_saves;
use self::content_validation::print_cleo_content_validation;
use self::script_dependencies::print_cleo_script_dependencies;
use self::text_key_conflicts::print_text_key_conflicts;
use self::cleo_config::print_cleo_config;
use self::cleo_log::print_cleo_log_diagnostics;
pub use self::cleo_scripts::cleo_script_version;
pub use self::cleo_plugins::bundled_plugin_status;
pub use self::cleo_modules::{SAMPLE_SRTTR_FILE, is_cleo_module};
pub use self::content_validation::is_pe_image;

pub fn render_game_script_inventory(game_root: &Path, layout: Option<&CleoLayout>) -> String
{
    let previous = crate::INVENTORY_OUTPUT.with(|slot| {
        return slot.replace(Some(String::new()));
    });
    render_inventory(game_root, layout);
    let output = crate::INVENTORY_OUTPUT.with(|slot| {
        return slot.replace(previous);
    });
    return output.unwrap_or_default();
}

/// Print the ASI and CLEO inventory for a game folder.
pub fn print_game_script_inventory(game_root: &Path, layout: Option<&CleoLayout>)
{
    let text = render_game_script_inventory(game_root, layout);
    print!("{text}");
}

fn render_inventory(game_root: &Path, layout: Option<&CleoLayout>)
{
    let asi_files = list_matching(game_root, |path| has_extension_equal_to(path, "asi"));
    let cleo_scripts = collect_cleo_scripts(layout);
    let cleo_plugins = collect_cleo_plugins(layout);

    inventory_println!();
    print_root_asi_files(asi_files);
    print_cleo_scripts(layout, &cleo_scripts);
    print_cleo_subfolder_scripts(layout);
    print_cleo_plugins(layout, &cleo_plugins);
    print_cleo_blacklisted_plugins(layout, &cleo_plugins);
    print_cleo_modules(layout);
    print_cleo_saves(layout);
    print_cleo_bundled_plugin_checklist(layout, &cleo_plugins);
    print_cleo_content_validation(&cleo_scripts, &cleo_plugins);
    print_text_key_conflicts(layout);
    print_cleo_script_dependencies(layout, &cleo_scripts, &cleo_plugins);
    print_cleo_config(layout);
    print_cleo_log_diagnostics(layout);
}

#[cfg(test)]
mod tests;
