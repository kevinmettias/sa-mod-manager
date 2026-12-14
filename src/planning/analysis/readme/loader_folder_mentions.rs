//! Mentions of loader folders in a readme line: CLEO and its subfolders, scripts, plugins and `ModLoader`.

use super::{has_line_token, LineNeedle, GameAdapterId};

/// The CLEO subfolder a line names as a folder ("your `cleo_plugins` folder",
/// read as "cleo plugins folder" once normalized): CLEO 5 loads plugins,
/// text, modules and saves each from its own folder, so a readme naming one
/// means it, not CLEO/ itself. "The CLEO plugins" alone names files.
pub(in crate::planning::analysis) fn cleo_subfolder_mention(line: &str) -> Option<&'static str>
{
    return CLEO_SUBFOLDERS.iter().copied().find(|folder| {
        let spaced = folder.replace('_', " ");
        return [*folder, spaced.as_str()].iter().any(|name| {
            let phrases = [format!("{name} folder"), format!("{name} directory"), format!("folder {name}"), format!("/{name}")];
            return phrases.iter().any(|phrase| line.contains(phrase.as_str()));
        });
    });
}

pub(in crate::planning::analysis) const CLEO_SUBFOLDERS: [&str; 4] = ["cleo_plugins", "cleo_text", "cleo_modules", "cleo_saves"];

pub(in crate::planning::analysis) fn has_cleo_mention(line: &str) -> bool
{
    return has_line_token(LineNeedle { line, needle: "cleo" })
        || line.contains("cleo folder")
        || line.contains("cleo directory")
        || line.contains("cleo dir")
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

/// Whether a line's "mod loader" can be San Andreas's ModLoader, the folder a
/// `modloader` target means. Other games have no ModLoader: in a GTA V readme
/// the words name Lenny's Mod Loader, and that game maps the target to its
/// root. An install the manager cannot identify is treated as San Andreas.
pub(in crate::planning::analysis) fn has_sa_modloader_name(line: &str, adapter: Option<GameAdapterId>) -> bool
{
    return has_modloader_mention(line)
        && adapter.is_none_or(GameAdapterId::has_sa_runtime_mechanics);
}

pub(in crate::planning::analysis) fn has_modloader_mention(line: &str) -> bool
{
    return line.contains("modloader") || line.contains("mod loader") || line.contains("mod-loader");
}
