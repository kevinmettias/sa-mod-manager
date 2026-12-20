//! Mentions of loader folders in a readme line: CLEO and its subfolders, scripts, plugins and `ModLoader`.

use super::{has_line_token, LineNeedle};

/// The CLEO subfolder a line names as a folder ("your `cleo_plugins` folder",
/// read as "cleo plugins folder" once normalized), using the destination keys
/// the loaded package declares under `cleo_*`. CLEO 5 loads plugins, text,
/// modules and saves each from its own folder, so a readme naming one means
/// it, not CLEO/ itself. "The CLEO plugins" alone names files.
pub(in crate::planning::analysis) fn cleo_subfolder_mention(
    context: &crate::game::GameContext,
    line: &str,
) -> Option<String>
{
    let placement = context.placement_spec()?;
    return placement
        .destinations
        .keys()
        .map(|key| key.as_str())
        .filter(|key| key.starts_with("cleo_") && *key != "cleo")
        .find(|folder| {
            let spaced = folder.replace('_', " ");
            return [*folder, spaced.as_str()].iter().any(|name| {
                let phrases = [
                    format!("{name} folder"),
                    format!("{name} directory"),
                    format!("folder {name}"),
                    format!("/{name}"),
                ];
                return phrases.iter().any(|phrase| line.contains(phrase.as_str()));
            });
        })
        .map(str::to_string);
}

pub(in crate::planning::analysis) fn has_cleo_mention(line: &str) -> bool
{
    let words = crate::constants::cleo_component_words();
    return words.iter().any(|word| {
        has_line_token(LineNeedle { line, needle: word })
            || line.contains(&format!("{word} folder"))
            || line.contains(&format!("{word} directory"))
            || line.contains(&format!("{word} dir"))
    });
}

/// The folder a script hook (and San Andreas' ASI loader) loads from, named
/// as a folder: "your scripts folder", "folder scripts", "…/scripts". The bare
/// word is not enough: "copy the .cs scripts into the game folder" names
/// files, not this folder.
pub(in crate::planning::analysis) fn has_scripts_folder_mention(line: &str) -> bool
{
    return ["scripts folder", "scripts directory", "folder scripts", "directory scripts", "/scripts"]
        .iter()
        .any(|phrase| line.contains(phrase));
}

/// The folder ASI loaders read plugins from (GTA IV's, and Ultimate ASI
/// Loader in every game), named as a folder: "your plugins folder",
/// "folder plugins", "…/plugins". A line naming CLEO's `cleo_plugins` is
/// read as CLEO's before this is asked.
pub(in crate::planning::analysis) fn has_plugins_folder_mention(line: &str) -> bool
{
    return ["plugins folder", "plugins directory", "folder plugins", "directory plugins", "/plugins"]
        .iter()
        .any(|phrase| line.contains(phrase));
}

pub(in crate::planning::analysis) fn has_modloader_mention(line: &str) -> bool
{
    let words = crate::constants::modloader_component_words();
    return words.iter().any(|word| line.contains(word));
}
