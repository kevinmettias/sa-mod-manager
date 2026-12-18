//! How a readme names the game's install folder: game-name aliases and `main ... folder` phrases.

use crate::game::GameContext;

pub(in crate::planning::analysis) fn has_install_folder_name(line: &str, aliases: &[String]) -> bool
{
    return has_game_root_mention(line) || has_game_name_root_mention(line, aliases);
}

pub(in crate::planning::analysis) const MIN_GAME_NAME_ALIAS_LENGTH: usize = 4;

/// "in your GTA San Andreas" names the install folder. The game name must not
/// be followed by a path separator: "GTA San Andreas\modloader" names a
/// subfolder, not the root.
pub(in crate::planning::analysis) fn has_game_name_root_mention(line: &str, aliases: &[String]) -> bool
{
    for alias in aliases
    {
        let Some((_, rest)) = line.split_once(alias.as_str()) else {
            continue;
        };
        let rest = rest.trim_start();
        let follows_path = matches!(rest.chars().next(), Some('/') | Some('\\'));
        if follows_path
        {
            continue;
        }
        return true;
    }
    return false;
}

/// The game's root vocabulary: a loaded package's placement root aliases (or
/// the compiled adapter's), plus the display name, so both "GTA 5 directory"
/// and "Grand Theft Auto V folder" name the install root.
pub(in crate::planning::analysis) fn install_root_aliases(context: &GameContext) -> Vec<String>
{
    let mut aliases: Vec<String> = if let Some(spec) = context.placement_spec()
    {
        spec.root_aliases.clone()
    }
    else if let Some(install) = context.install.as_ref()
    {
        install
            .adapter
            .root_aliases()
            .iter()
            .map(|alias| alias.to_string())
            .collect()
    }
    else
    {
        Vec::new()
    };
    let display_name: Option<String> = context
        .install
        .as_ref()
        .map(|install| install.display_name.clone())
        .or_else(|| context.metadata().and_then(|metadata| metadata.name.clone()))
        .or_else(|| {
            context
                .external_packages
                .first()
                .map(|package| package.game.as_str().to_string())
        });
    if let Some(display_name) = display_name
    {
        for alias in game_name_aliases(&display_name)
        {
            if !aliases.contains(&alias)
            {
                aliases.push(alias);
            }
        }
    }
    return aliases;
}

/// Folder aliases a readme can use for the game's install folder: the detected
/// game name and each alternative in a combined display name ("GTA IV /
/// EFLC"). Short aliases are refused so a stray word is not read as the root.
pub(in crate::planning::analysis) fn game_name_aliases(display_name: &str) -> Vec<String>
{
    let mut aliases = Vec::new();
    for part in display_name.split('/')
    {
        let alias = part.trim().to_ascii_lowercase();
        if alias.len() < MIN_GAME_NAME_ALIAS_LENGTH
        {
            continue;
        }
        if !aliases.contains(&alias)
        {
            aliases.push(alias);
        }
    }
    return aliases;
}

pub(in crate::planning::analysis) fn has_game_root_mention(line: &str) -> bool
{
    return line.contains("game root")
        || line.contains("root folder")
        || line.contains("root directory")
        || line.contains("main folder")
        || line.contains("main directory")
        || line.contains("install folder")
        || line.contains("installation folder")
        || line.contains("install directory")
        || line.contains("installation directory")
        || line.contains("game folder")
        || line.contains("game directory")
        || line.contains("gta folder")
        || line.contains("gta directory")
        || line.contains("gta sa folder")
        || line.contains("gta sa directory")
        || line.contains("gta san andreas folder")
        || line.contains("gta san andreas directory")
        || line.contains("folder with the game")
        || line.contains("folder where gta sa exe")
        || line.contains("directory where gta sa exe")
        || line.contains("folder with gta sa exe")
        || line.contains("gta sa exe")
        || line.contains("carpeta del juego")
        || line.contains("directorio del juego")
        || line.contains("pasta do jogo")
        || line.contains("diretorio do jogo")
        || line.contains("folderu gry")
        || line.contains("katalogu gry")
        || line.contains("papku s igroy")
        || line.contains("papka igry")
        || has_main_qualifier_folder_mention(line);
}

pub(in crate::planning::analysis) const MAX_QUALIFIER_WORDS: usize = 3;

/// "main <qualifier> folder/directory" names the game root when the qualifier
/// is a short game-title phrase ("main GTA V folder", "main game directory").
/// A qualifier naming a game subfolder ("main mods folder") keeps its own
/// meaning, so it is not treated as the root.
pub(in crate::planning::analysis) fn has_main_qualifier_folder_mention(line: &str) -> bool
{
    let subfolder_words = [
        "data", "models", "text", "anim", "audio", "cleo", "modloader", "mods", "scripts",
        "plugins", "update",
    ];
    let words: Vec<&str> = line.split_whitespace().collect();
    for (index, word) in words.iter().enumerate()
    {
        if *word != "main"
        {
            continue;
        }
        let mut names_folder = false;
        let mut names_subfolder = false;
        for qualifier in words.iter().skip(index.saturating_add(1)).take(MAX_QUALIFIER_WORDS)
        {
            if matches!(*qualifier, "folder" | "directory")
            {
                names_folder = true;
                break;
            }
            names_subfolder = names_subfolder || subfolder_words.contains(qualifier);
        }
        if names_folder && !names_subfolder
        {
            return true;
        }
    }
    return false;
}
