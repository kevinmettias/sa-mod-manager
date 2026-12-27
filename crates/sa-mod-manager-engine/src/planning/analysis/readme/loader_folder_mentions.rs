//! Mentions of loader folders in a readme line: the script folder and its subfolders, and the folder loader's.

use super::{has_line_token, LineNeedle};

/// The subfolder of the script folder a line names as a folder ("your
/// `cleo_plugins` folder", read as "cleo plugins folder" once normalized), using
/// the destination keys the package declares under the key of its script folder.
/// A script loader may take plugins, text, modules and saves each from its own
/// folder, so a readme naming one means it, not the script folder itself. "The
/// CLEO plugins" alone names files.
pub(in crate::planning::analysis) fn script_subfolder_mention(
    context: &crate::game::GameContext,
    line: &str,
) -> Option<String>
{
    let placement = context.placement_spec()?;
    let script_key = placement
        .readme_target_roles
        .get("script")?
        .as_str()
        .to_string();
    let subfolder_prefix = format!("{script_key}_");
    let mut best: Option<(usize, &str)> = None;
    for folder in placement
        .destinations
        .keys()
        .map(|key| return key.as_str())
        .filter(|key| return *key != script_key && key.starts_with(&subfolder_prefix))
    {
        let spaced = folder.replace('_', " ");
        let mut found: Option<usize> = None;
        for name in [folder, spaced.as_str()]
        {
            let phrases = [
                format!("{name} folder"),
                format!("{name} directory"),
                format!("folder {name}"),
                format!("/{name}"),
            ];
            for phrase in phrases
            {
                if let Some(position) = line.find(phrase.as_str())
                {
                    found = Some(found.map_or(position, |current| return current.min(position)));
                }
            }
        }
        let Some(position) = found else
        {
            continue;
        };
        match best
        {
            None => best = Some((position, folder)),
            Some((best_position, _)) if position < best_position =>
            {
                best = Some((position, folder));
            }
            Some((best_position, _)) if position == best_position =>
            {
                return None;
            }
            Some(_) =>
            {}
        }
    }
    return best.map(|(_, folder)| return folder.to_string());
}

pub(in crate::planning::analysis) fn has_script_folder_mention(line: &str) -> bool
{
    let words = crate::declared_names::script_component_words();
    return words.iter().any(|word| {
        has_line_token(LineNeedle { line, needle: word })
            || line.contains(&format!("{word} folder"))
            || line.contains(&format!("{word} directory"))
            || line.contains(&format!("{word} dir"))
    });
}

/// Whether a line names a destination folder as a folder: "your scripts
/// folder", "folder scripts", "…/scripts". The bare word is not enough:
/// "copy the .cs scripts into the game folder" names files, not this folder.
/// The word comes from the loaded package's declared readme target.
pub(in crate::planning::analysis) fn folder_word_mentioned(line: &str, target: &str) -> bool
{
    let word = target
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(target)
        .trim()
        .to_ascii_lowercase();
    if word.is_empty()
    {
        return false;
    }
    return [
        format!("{word} folder"),
        format!("{word} directory"),
        format!("folder {word}"),
        format!("directory {word}"),
        format!("/{word}"),
    ]
    .iter()
    .any(|phrase| line.contains(phrase));
}

pub(in crate::planning::analysis) fn has_loader_mention(line: &str) -> bool
{
    let words = crate::declared_names::loader_component_words();
    return words.iter().any(|word| line.contains(word));
}
