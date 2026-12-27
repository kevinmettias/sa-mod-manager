//! How a readme names the game's install folder: game-name aliases and `main ... folder` phrases.

use crate::game::GameContext;

/// What a readme calls the game's install folder, and the folders inside it.
#[derive(Debug, Default)]
pub(in crate::planning::analysis) struct InstallRootWords
{
    /// Readme-usable names for the install folder ("gta san andreas").
    pub(in crate::planning::analysis) aliases: Vec<String>,
    /// Lowercased names of the folders the game's package knows in it.
    pub(in crate::planning::analysis) folders: Vec<String>,
}

pub(in crate::planning::analysis) fn install_root_words(context: &GameContext) -> InstallRootWords
{
    return InstallRootWords {
        aliases: install_root_aliases(context),
        folders: game_folder_names(context),
    };
}

/// The top folder of every place in the game the package's placement and
/// content rules name.
fn game_folder_names(context: &GameContext) -> Vec<String>
{
    let mut named: Vec<&str> = Vec::new();
    if let Some(placement) = context.placement_spec()
    {
        for folders in [&placement.game_directories, &placement.readme_asset_folders, &placement.overlay_folders]
        {
            named.extend(folders.iter().map(String::as_str));
        }
        named.extend(placement.readme_targets.values().map(String::as_str));
    }
    if let Some(compatibility) = context.compatibility()
    {
        let content = &compatibility.content;
        named.extend(content.loose_overlay_folder.as_deref());
        for folders in [&content.script_folders, &content.mod_root_folders]
        {
            named.extend(folders.iter().map(String::as_str));
        }
    }
    let mut folders: Vec<String> = Vec::new();
    for name in named
    {
        let top = name.split('/').next().unwrap_or(name).to_ascii_lowercase();
        if !matches!(top.as_str(), "" | ".") && !folders.contains(&top)
        {
            folders.push(top);
        }
    }
    return folders;
}

pub(in crate::planning::analysis) fn has_install_folder_name(line: &str, words: &InstallRootWords) -> bool
{
    return has_game_root_mention(line, &words.folders) || has_game_name_root_mention(line, &words.aliases);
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
fn install_root_aliases(context: &GameContext) -> Vec<String>
{
    let mut aliases: Vec<String> = context
        .placement_spec()
        .map(|spec| spec.root_aliases.clone())
        .unwrap_or_default();
    if let Some(spec) = context.placement_spec()
    {
        for phrase in &spec.root_phrases
        {
            if !aliases.contains(phrase)
            {
                aliases.push(phrase.clone());
            }
        }
    }
    let display_name: Option<String> = context
        .install
        .as_ref()
        .map(|install| install.display_name.clone());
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

pub(in crate::planning::analysis) fn has_game_root_mention(line: &str, game_folders: &[String]) -> bool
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
        || line.contains("folder with the game")
        || line.contains("carpeta del juego")
        || line.contains("directorio del juego")
        || line.contains("pasta do jogo")
        || line.contains("diretorio do jogo")
        || line.contains("folderu gry")
        || line.contains("katalogu gry")
        || line.contains("papku s igroy")
        || line.contains("papka igry")
        || has_main_qualifier_folder_mention(line, game_folders);
}

pub(in crate::planning::analysis) const MAX_QUALIFIER_WORDS: usize = 3;

/// "main <qualifier> folder/directory" names the game root when the qualifier
/// is a short game-title phrase ("main GTA V folder", "main game directory").
/// A qualifier naming one of the game's folders, or a folder of mods ("main
/// mods folder"), keeps its own meaning, so it is not treated as the root.
fn has_main_qualifier_folder_mention(line: &str, game_folders: &[String]) -> bool
{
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
            names_subfolder = names_subfolder
                || *qualifier == "mods"
                || game_folders.iter().any(|folder| return folder == qualifier)
                || crate::declared_names::is_script_folder_word(qualifier)
                || crate::declared_names::is_loader_folder_word(qualifier);
        }
        if names_folder && !names_subfolder
        {
            return true;
        }
    }
    return false;
}
