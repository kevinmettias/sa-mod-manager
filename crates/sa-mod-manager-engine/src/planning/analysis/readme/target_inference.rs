//! Infers the game folder a readme line installs into, including the game asset folders it names.

use super::{InstallRootWords, script_subfolder_mention, has_script_folder_mention, folder_word_mentioned, has_install_folder_name, file_name, has_line_token, LineNeedle};

pub(in crate::planning::analysis) fn infer_target_from_line(
    line: &str,
    source: Option<&str>,
    root_words: &InstallRootWords,
    game_context: &crate::game::GameContext,
) -> Option<String>
{
    if let Some(spec) = game_context.placement_spec()
    {
        for key in &spec.readme_archive_targets
        {
            if let Some(target) = readme_target_by_key(game_context, key)
                && readme_target_mentioned(game_context, &target, line)
            {
                // The mod's own ModLoader folder is decided by the plan, not here.
                return Some(target);
            }
        }
    }
    if let Some(subfolder) = script_subfolder_mention(game_context, line)
    {
        return Some(subfolder);
    }
    if has_script_folder_mention(line)
        && let Some(target) = readme_target_for_role(game_context, "script")
    {
        return Some(target);
    }
    if game_context.readme_loader_named(line)
        && let Some(target) = readme_target_for_role(game_context, "loader")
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
    if let Some(target) = readme_target_for_role(game_context, "scripts")
        && folder_word_mentioned(line, &target)
    {
        return Some(target);
    }
    if let Some(target) = readme_target_for_role(game_context, "plugins")
        && folder_word_mentioned(line, &target)
    {
        return Some(target);
    }
    if let Some(target) = declared_readme_target_word(game_context, line)
    {
        return Some(target);
    }
    if has_install_folder_name(line, root_words)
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

/// A destination word the loaded package declares: a `[readme_targets]` key
/// (resolved to its declared folder) or a `[destinations]` key used directly
/// as a target kind. This keeps readme routing package-driven for games and
/// custom destinations beyond the host's canonical loader words.
fn declared_readme_target_word(
    game_context: &crate::game::GameContext,
    line: &str,
) -> Option<String>
{
    let spec = game_context.placement_spec()?;
    let lower = line.to_ascii_lowercase();
    for (key, target) in &spec.readme_targets
    {
        if is_role_readme_key(spec, key.as_str())
        {
            continue;
        }
        if line_names_target_word(&lower, key.as_str())
        {
            return Some(target.clone());
        }
    }
    for key in spec.destinations.keys()
    {
        if is_destination_of_a_route(spec, key.as_str())
        {
            continue;
        }
        if line_names_target_word(&lower, key.as_str())
        {
            return Some(key.as_str().to_string());
        }
    }
    return None;
}

fn is_role_readme_key(
    spec: &crate::capabilities::package_store::PlacementSpec,
    key: &str,
) -> bool
{
    return spec
        .readme_target_roles
        .values()
        .any(|declared| return declared.as_str() == key);
}

/// Whether the host places content of a kind it recognises at `key`: such a destination has words
/// of its own in readme files, which are read before this.
fn is_destination_of_a_route(spec: &crate::capabilities::package_store::PlacementSpec, key: &str) -> bool
{
    if key == crate::model::TargetKind::BOOTSTRAP.key()
        || key == crate::model::TargetKind::DIRECT_MANAGED.key()
    {
        return true;
    }
    return crate::settings::component_rules()
        .iter()
        .filter_map(|rule| return rule.strategy.as_ref()?.destination_id())
        .filter_map(|route| return spec.destination_of_route(&route))
        .any(|destination| return destination.as_str() == key);
}

/// Built-in target/runtime words the host already interprets before asking
/// package placement for custom destination words.
fn line_names_target_word(line: &str, key: &str)
-> bool
{
    let key = key.to_ascii_lowercase();
    let spaced = key.replace('_', " ");
    return [key.as_str(), spaced.as_str()]
        .iter()
        .any(|word| has_line_token(LineNeedle { line, needle: word }));
}

fn readme_target_for_role(game_context: &crate::game::GameContext, role: &str) -> Option<String>
{
    let spec = game_context.placement_spec()?;
    let key = spec.readme_target_roles.get(role)?;
    return spec.readme_targets.get(key).cloned();
}

fn readme_target_by_key(game_context: &crate::game::GameContext, key: &str) -> Option<String>
{
    return game_context
        .placement_spec()?
        .readme_targets
        .iter()
        .find(|(declared, _)| return declared.as_str() == key)
        .map(|(_, target)| return target.clone());
}

/// Whether a line names a readme target through a package-declared mention
/// phrase (for example `gta3.img` aliases in `[[source_hint]]`).
fn readme_target_mentioned(
    game_context: &crate::game::GameContext,
    target: &str,
    line: &str,
) -> bool
{
    let Some(spec) = game_context.readme_spec() else
    {
        return false;
    };
    let target = target.to_ascii_lowercase();
    return spec.source_hints.iter().any(|hint| {
        (target == hint.target || target.ends_with(&format!("/{}", hint.target)))
            && hint
                .mention_phrases
                .iter()
                .any(|phrase| line.contains(phrase.as_str()))
    });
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
