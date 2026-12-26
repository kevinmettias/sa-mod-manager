use crate::prelude::*;

mod infrastructure_checklist;
mod adapter_content_folders;
mod cleo_runtime;
mod modloader_runtime;
mod cleo_health_findings;
mod cleo_files;
mod script_inventory;

use self::infrastructure_checklist::{print_game_infrastructure, print_infrastructure_items};
use self::adapter_content_folders::print_adapter_content_folders;
pub(crate) use self::cleo_runtime::{CleoLayout, CleoRuntime, cleo_layout, detect_cleo_runtime, is_legacy_cleo_runtime};
pub(crate) use self::modloader_runtime::{ModloaderLayout, loader_label, modloader_layout};
pub(crate) use self::cleo_health_findings::{CleoDiagnostics, collect_cleo_diagnostics};
use self::cleo_health_findings::{blacklisted_plugin_paths, collect_text_key_conflicts};
use self::cleo_files::{collect_cleo_plugins, collect_cleo_scripts, plugin_stem_lower};
use self::script_inventory::print_game_script_inventory;

pub(crate) fn inspect_game(game_root: &Path) -> Result<(), AppError>
{
    println!("game: {}", game_root.display());
    println!("exists: {}", game_root.exists());
    println!();
    print_interrupted_install_notice(game_root)?;
    let context = crate::game::GameContext::resolve(game_root);
    if let Some(external) = context.external_install()
    {
        println!("external package game: {}", external.display_name);
        if external.display_name != external.game.as_str()
        {
            println!("game id: {}", external.game);
        }
        println!("root: {}", external.root.display());
        for variant in &external.variants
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
        print_infrastructure_items(&inspect_infrastructure(game_root));
        return Ok(());
    }
    print_game_infrastructure(game_root, &context);
    // CLEO's script/module inventory describes the ModLoader runtime; another
    // game's content lives in its package-declared content folders.
    if context.has_modloader_runtime()
    {
        return print_game_script_inventory(game_root);
    }
    print_adapter_content_folders(game_root, &context);
    return Ok(());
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
