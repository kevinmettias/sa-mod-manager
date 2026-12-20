//! Infers the game folder a readme line installs into, including the game asset folders it names.

use super::{cleo_subfolder_mention, has_cleo_mention, has_scripts_folder_mention, has_plugins_folder_mention, has_install_folder_name, file_name, has_line_token, LineNeedle};

pub(in crate::planning::analysis) fn infer_target_from_line(
    line: &str,
    source: Option<&str>,
    game_root_aliases: &[String],
    game_context: &crate::game::GameContext,
) -> Option<String>
{
    if has_gta3_img_mention(line)
        && let Some(target) = readme_target(game_context, "gta3_img")
    {
        // The mod's own ModLoader folder is decided by the plan, not here.
        return Some(target);
    }
    if let Some(subfolder) = cleo_subfolder_mention(game_context, line)
    {
        return Some(subfolder);
    }
    if has_cleo_mention(line)
        && let Some(target) = readme_target(game_context, "cleo")
    {
        return Some(target);
    }
    if game_context.readme_loader_named(line)
        && let Some(target) = readme_target(game_context, "modloader")
    {
        return Some(target);
    }
    let asset_folders: &[String] = game_context
        .placement_spec()
        .map(|spec| spec.readme_asset_folders.as_slice())
        .unwrap_or(&[]);
    for folder in asset_folders
    {
        if has_game_asset_folder_mention(GameAssetFolderMention { line, folder })
        {
            return Some(folder.clone());
        }
    }
    if has_scripts_folder_mention(line)
        && let Some(target) = readme_target(game_context, "scripts")
    {
        return Some(target);
    }
    if has_plugins_folder_mention(line)
        && let Some(target) = readme_target(game_context, "plugins")
    {
        return Some(target);
    }
    if has_install_folder_name(line, game_root_aliases)
    {
        if let Some(source) = source
        {
            let source_name = file_name(&source.to_ascii_lowercase()).to_string();
            let declared_target = game_context.placement_spec().is_some_and(|spec| {
                spec.readme_targets
                    .values()
                    .any(|target| target.eq_ignore_ascii_case(&source_name))
            });
            if asset_folders.contains(&source_name)
                || declared_target
                || game_context.readme_loader_named(&source_name)
            {
                return Some(source_name);
            }
        }
        return Some(".".to_string());
    }
    return None
}

fn readme_target(game_context: &crate::game::GameContext, key: &str) -> Option<String>
{
    return game_context
        .placement_spec()?
        .readme_targets
        .iter()
        .find(|(declared, _)| declared.as_str() == key)
        .map(|(_, target)| target.clone());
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
pub(in crate::planning::analysis) fn asset_folders_named_in_line(
    game_context: &crate::game::GameContext,
    line: &str,
) -> Vec<String>
{
    let Some(spec) = game_context.placement_spec() else
    {
        return Vec::new();
    };
    return spec
        .readme_asset_folders
        .iter()
        .filter(|folder| {
            has_game_asset_folder_mention(GameAssetFolderMention { line, folder })
        })
        .cloned()
        .collect();
}

pub(in crate::planning::analysis) fn has_game_asset_folder_mention(mention: GameAssetFolderMention<'_>) -> bool
{
    let line = mention.line;
    let folder = mention.folder;
    return has_line_token(LineNeedle { line, needle: folder })
        && (line.contains("folder") || line.contains("directory") || line.contains("copy"));
}
