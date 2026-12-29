//! `memory loaded`: which plugins of the mods the running game has loaded, and why others are missing.

use crate::prelude::AppError;
use crate::workspace::game_memory::Purpose;
use crate::workspace::game_memory::changed_code::Author;
use crate::workspace::game_memory::loaded_mods::{LoadedMods, Plugin};
use super::{Given, open, print_json_report};

pub(super) fn loaded(given: Given) -> Result<(), AppError>
{
    given.nothing_more()?;
    let found = open(&given, Purpose::Look)?.loaded_mods();
    if given.is_json()
    {
        return print_json(&found);
    }
    if found.plugins.is_empty()
    {
        println!("the active profile has no plugin, and none lies in the folders of the loaders");
    }
    else
    {
        println!("{} of {} plugins are loaded", found.count_loaded(), found.plugins.len());
    }
    if found.is_loader_missing()
    {
        println!("not one of them is, so their loader is missing or does not work");
    }
    for plugin in found.plugins.iter().filter(|plugin| return !plugin.is_loaded)
    {
        println!("  not loaded: {}", line(plugin));
        for reason in &plugin.reasons
        {
            println!("    {reason}");
        }
        if plugin.reasons.is_empty() && !found.is_loader_missing()
        {
            println!("    its file says nothing against it: its loader left it out, or it ended itself; the loader's log may tell");
        }
    }
    if given.has("--all")
    {
        found.plugins.iter().filter(|plugin| return plugin.is_loaded).for_each(|plugin| println!("  loaded: {}", line(plugin)));
    }
    let is_told = |from: &Author| return given.has("--all") || matches!(from, Author::Outside { .. });
    for other in found.others.iter().filter(|other| return is_told(&other.from))
    {
        println!("  {}: {}", if matches!(other.from, Author::Outside { .. }) { "from another program" } else { "of the game" }, other.path);
    }
    if !given.has("--all")
    {
        println!("`memory loaded --all` lists the loaded ones and the files of the game as well");
    }
    return Ok(());
}

fn line(plugin: &Plugin) -> String
{
    return plugin.mod_id.as_ref().map_or_else(|| return format!("{}  of no mod", plugin.file), |id| return format!("{}  mod {id}", plugin.file));
}

fn print_json(found: &LoadedMods) -> Result<(), AppError>
{
    let plugins: Vec<_> = found.plugins.iter().map(|plugin| {
        return serde_json::json!({ "file": plugin.file, "mod": plugin.mod_id, "is_loaded": plugin.is_loaded, "reasons": plugin.reasons });
    }).collect();
    let others: Vec<_> = found.others.iter().map(|other| {
        return serde_json::json!({ "path": other.path, "mod": other.from.mod_id(), "is_of_game": !matches!(other.from, Author::Outside { .. }) });
    }).collect();
    return print_json_report(&serde_json::json!({
        "loaded": found.count_loaded(), "count": found.plugins.len(), "is_loader_missing": found.is_loader_missing(), "plugins": plugins, "others": others,
    }));
}
