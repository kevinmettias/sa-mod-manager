//! Copy destinations refined by the folder a readme names, creates, or recognizes as the game root.

use crate::reporting::file_name;

/// A path target derived from a readme naming the folder itself ("copy the
/// miura folder to …\dlcpacks") is that folder inside the destination, not its
/// contents flattened into it.
pub(crate) fn target_with_named_folder(line: &str, source: Option<&str>, target: String) -> String
{
    let Some(source) = source else {
        return target;
    };
    let name = file_name(source);
    if name.is_empty()
    {
        return target;
    }
    let lower_line = line.to_ascii_lowercase();
    let lower_name = name.to_ascii_lowercase();
    // "Copy the contents of the folder X" (or "everything from X") flattens X
    // into the destination; the folder's own name is not kept. The same is true
    // when the sentence says to take the *files* from X ("Extract files from
    // folder WrapperVersion to your game folder"): the folder is a container,
    // not part of the destination path.
    let flattens_folder = lower_line.contains("contents of")
        || lower_line.contains("content of")
        || lower_line.contains("everything from")
        || lower_line.contains("all files from")
        || lower_line.contains("all the files from")
        || lower_line.contains("folders from")
        || lower_line.contains("files from")
        || lower_line.contains("file from")
        || lower_line.contains("files in")
        || lower_line.contains("files inside")
        || lower_line.contains("files within");
    if flattens_folder
    {
        return target;
    }
    // Readmes write the name on either side of the word: "the miura folder"
    // and `folder "mvisiongt"`. Quotes are not part of the name.
    let unquoted: String = lower_line
        .replace(['"', '\'', '\u{201c}', '\u{201d}'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let names_folder = unquoted.contains(&format!("{lower_name} folder"))
        || unquoted.contains(&format!("folder {lower_name}"))
        || unquoted.contains(&format!("folder called {lower_name}"))
        || unquoted.contains(&format!("folder named {lower_name}"));
    if !names_folder
    {
        return target;
    }
    let lower_target = target.to_ascii_lowercase();
    if lower_target == lower_name || lower_target.ends_with(&format!("/{lower_name}"))
    {
        return target;
    }
    return format!("{target}/{name}");
}

/// Whether a source folder carries the game install's own name (`GTAIV`): it
/// is dropped at the root as its contents, never nested as `<game>/<game>`.
pub(crate) fn is_game_root_folder_name(source: Option<&str>, aliases: &[String]) -> bool
{
    let Some(source) = source else
    {
        return false;
    };
    let name = file_name(source).to_ascii_lowercase();
    return aliases.iter().any(|alias| alias == &name);
}

/// Words that ask the reader to make a new folder for the content.
pub(super) const CREATED_FOLDER_MARKERS: [&str; 8] = [
    "create a folder called ",
    "create a folder named ",
    "create a new folder called ",
    "create a new folder named ",
    "make a folder called ",
    "make a folder named ",
    "make a new folder called ",
    "make a new folder named ",
];

/// A destination with the folder the line says to create inside it ("create a
/// folder called mycar in …/dlcpacks"): the content goes in that folder, not
/// loose in the destination. A destination already ending in it is kept.
pub(crate) fn target_with_created_folder(line: &str, target: String) -> String
{
    let Some(name) = created_folder_name(line) else {
        return target;
    };
    let lower_target = target.to_ascii_lowercase();
    let lower_name = name.to_ascii_lowercase();
    if lower_target == lower_name || lower_target.ends_with(&format!("/{lower_name}"))
    {
        return target;
    }
    if target == "."
    {
        return name;
    }
    return format!("{}/{name}", target.trim_end_matches('/'));
}

/// The name of the folder a line says to create, quoted ("enzo02") or a bare
/// word (mycar), without trailing punctuation.
pub(super) fn created_folder_name(line: &str) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    let end = CREATED_FOLDER_MARKERS
        .iter()
        .find_map(|marker| lower.find(marker).and_then(|start| start.checked_add(marker.len())))?;
    let rest = line.get(end..)?.trim_start();
    let name = leading_name(rest).trim();
    let is_path_like = name.contains(['/', '\\']) || name == "." || name == "..";
    return (!name.is_empty() && !is_path_like).then(|| name.to_string());
}

/// The quoted span a text starts with, or its first word without trailing
/// punctuation.
pub(super) fn leading_name(text: &str) -> &str
{
    let Some(open) = text.chars().next().filter(|character| matches!(character, '"' | '\'' | '\u{201c}')) else
    {
        let word = text.split_whitespace().next().unwrap_or_default();
        return word.trim_end_matches(['.', ',', ';', ':', '!', ')']);
    };
    let inner = &text[open.len_utf8()..];
    let close = inner.find(['"', '\'', '\u{201d}']).unwrap_or(inner.len());
    return &inner[..close];
}
