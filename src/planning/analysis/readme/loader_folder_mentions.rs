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

pub(in crate::planning::analysis) fn has_modloader_mention(line: &str) -> bool
{
    let words = crate::constants::modloader_component_words();
    return words.iter().any(|word| line.contains(word));
}
