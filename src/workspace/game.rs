use crate::prelude::*;

mod infrastructure_checklist;
mod adapter_content_folders;
mod script_runtime;
mod modloader_runtime;
mod script_health;
mod script_files;
mod script_inventory;

use self::infrastructure_checklist::{print_game_infrastructure, print_infrastructure_items};
use self::adapter_content_folders::print_adapter_content_folders;
pub(crate) use self::script_runtime::{
    ScriptRuntimeLayout, ScriptRuntimeState, detect_script_runtime, installed_plugin_folder, legacy_generation,
    script_runtime_layout,
};
pub(crate) use self::modloader_runtime::{ModloaderLayout, loader_label, modloader_layout};
pub(crate) use self::script_health::{ScriptDiagnostics, collect_script_diagnostics};
use self::script_health::{blacklisted_plugin_paths, collect_text_key_conflicts};
use self::script_files::{collect_script_plugins, collect_scripts, plugin_stem_lower};
use self::script_inventory::print_game_script_inventory;

pub(crate) fn inspect_game(game_root: &Path) -> Result<(), AppError>
{
    println!("game: {}", game_root.display());
    println!("exists: {}", game_root.exists());
    println!();
    print_interrupted_install_notice(game_root)?;
    let context = crate::game::GameContext::resolve(game_root);
    if let Some(install) = &context.install
    {
        print_install(install);
    }
    print_game_infrastructure(game_root, &context);
    // A game without a script runtime keeps its content in the folders its
    // package names.
    let has_script_runtime = context
        .infrastructure_spec()
        .is_some_and(|spec| return spec.runtime_with(crate::model::RuntimeCapability::ScriptInventory).is_some());
    if has_script_runtime
    {
        return print_game_script_inventory(game_root);
    }
    print_adapter_content_folders(game_root, &context);
    return Ok(());
}

/// Which game this is, and the ways it can be launched.
fn print_install(install: &GameInstall)
{
    println!("{} [{}]", install.display_name, install.adapter);
    println!("root: {}", install.root);
    for variant in &install.variants
    {
        println!(
            "  {} ({}): {}",
            variant.display_name,
            variant.id,
            variant.executables.join(", ")
        );
        if !variant.episodes.is_empty()
        {
            println!("    episodes: {}", variant.episodes.join(", "));
        }
    }
    println!();
}

fn print_interrupted_install_notice(game_root: &Path) -> Result<(), AppError>
{
    if let Some(lock) = interrupted_install(game_root)?
    {
        println!(
            "WARNING: install {} was interrupted; run `recover` to roll it back",
            lock.txid
        );
        println!();
    }
    return Ok(());
}

#[cfg(test)]
mod tests;
