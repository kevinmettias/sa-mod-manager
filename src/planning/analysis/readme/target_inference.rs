//! Infers the game folder a readme line installs into, including the game asset folders it names.

use super::{GameAdapterId, cleo_subfolder_mention, has_cleo_mention, has_sa_modloader_name, has_scripts_folder_mention, has_plugins_folder_mention, has_install_folder_name, file_name, has_line_token, LineNeedle};

pub(in crate::planning::analysis) fn infer_target_from_line(
    line: &str,
    source: Option<&str>,
    game_root_aliases: &[String],
    game_context: &crate::game::GameContext,
    adapter: Option<GameAdapterId>,
) -> Option<String>
{
    if has_gta3_img_mention(line)
    {
        // The mod's own ModLoader folder is decided by the plan, not here.
        return Some(crate::planning::PACKAGE_GTA3_IMG_TARGET.to_string());
    }
    if let Some(subfolder) = cleo_subfolder_mention(line)
    {
        return Some(subfolder.to_string());
    }
    if has_cleo_mention(line)
    {
        return Some("CLEO".to_string());
    }
    if game_context.readme_loader_named(adapter, line)
    {
        return Some("modloader".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "data" })
    {
        return Some("data".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "models" })
    {
        return Some("models".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "text" })
    {
        return Some("text".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "anim" })
    {
        return Some("anim".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "audio" })
    {
        return Some("audio".to_string());
    }
    if has_scripts_folder_mention(line)
    {
        return Some("scripts".to_string());
    }
    if has_plugins_folder_mention(line)
    {
        return Some("plugins".to_string());
    }
    if has_install_folder_name(line, game_root_aliases)
    {
        if let Some(source) = source
        {
            let source_name = file_name(&source.to_ascii_lowercase()).to_string();
            if matches!(
                source_name.as_str(),
                "cleo" | "data" | "models" | "text" | "anim" | "audio" | "modloader"
            )
            {
                return Some(source_name);
            }
        }
        return Some(".".to_string());
    }
    return None
}

pub(in crate::planning::analysis) fn has_gta3_img_mention(line: &str) -> bool
{
    return line.contains("gta3 img")
        || line.contains("gta3img")
        || line.contains("gta3 image")
        || line.contains("img archive")
        || line.contains("models/gta3")
        || line.contains("models gta3")
}

pub(in crate::planning::analysis) struct GameAssetFolderMention<'a>
{
    pub(in crate::planning::analysis) line: &'a str,
    pub(in crate::planning::analysis) folder: &'a str,
}

/// The game asset folders a line names as sources. A line naming several
/// ("models,anim,data folders") is one sentence with several sources and must
/// not be reduced to a single source/target pair.
pub(in crate::planning::analysis) fn asset_folders_named_in_line(line: &str) -> Vec<&'static str>
{
    return ["models", "data", "text", "anim", "audio"]
        .into_iter()
        .filter(|folder| {
            has_game_asset_folder_mention(GameAssetFolderMention { line, folder })
        })
        .collect();
}

pub(in crate::planning::analysis) fn has_game_asset_folder_mention(mention: GameAssetFolderMention<'_>) -> bool
{
    let line = mention.line;
    let folder = mention.folder;
    return has_line_token(LineNeedle { line, needle: folder })
        && (line.contains("folder") || line.contains("directory") || line.contains("copy"));
}
