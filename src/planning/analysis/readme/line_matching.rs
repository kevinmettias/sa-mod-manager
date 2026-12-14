//! Whole-word, phrase and path matching inside a normalized readme line.

use super::name_words;

#[derive(Clone, Copy)]
pub(in crate::planning::analysis) struct LineNeedle<'a>
{
    pub(in crate::planning::analysis) line: &'a str,
    pub(in crate::planning::analysis) needle: &'a str,
}

pub(in crate::planning::analysis) fn has_line_path(line_path: LinePath<'_>) -> bool
{
    let line = line_path.line;
    let path = line_path.path;
    if has_line_token(LineNeedle { line, needle: path })
    {
        return true;
    }
    // Only a multi-segment path can be written with spaces between its
    // segments. A one-word name must be a whole token: "mod" is not present
    // because the line says "modloader".
    if !path.contains('/')
    {
        return false;
    }
    let path_words = path.replace('/', " ");
    return line.contains(&path_words);
}

pub(in crate::planning::analysis) fn has_named_file_in_folder(folder: &str, files: &[String]) -> bool
{
    let prefix = format!("{}/", folder.to_ascii_lowercase());
    return files
        .iter()
        .any(|path| path.to_ascii_lowercase().starts_with(&prefix));
}

pub(in crate::planning::analysis) fn has_name_mention(line: &str, name: &str) -> bool
{
    let words = name_words(&name.to_ascii_lowercase());
    return !words.is_empty() && has_line_token(LineNeedle { line, needle: &words });
}

pub(in crate::planning::analysis) fn has_line_phrase(line: &str, phrase: &str) -> bool
{
    if phrase.is_empty()
    {
        return false;
    }
    if line == phrase || line.starts_with(&(phrase.to_string() + " "))
    {
        return true;
    }
    return line.contains(&format!(" {phrase} ")) || line.ends_with(&format!(" {phrase}"));
}

pub(in crate::planning::analysis) struct LinePath<'a>
{
    pub(in crate::planning::analysis) line: &'a str,
    pub(in crate::planning::analysis) path: &'a str,
}

/// Strip quotes and punctuation from a word's edges so a quoted folder name
/// still matches: readmes write `"models"`, `'models'`, `(models)` and, in a
/// file decoded from a legacy codepage, `�models�`. Dots, dashes and
/// underscores stay: they are part of folder names such as `-Main` or
/// `v1.0.2`.
pub(in crate::planning::analysis) fn trim_name_edges(part: &str) -> &str
{
    return part.trim_matches(|character: char| {
        !(character.is_alphanumeric() || character == '_' || character == '-' || character == '.')
    });
}

/// Whether the line holds `token` as whole words. A one-word token is one of
/// the line's words; a phrase (`infernus txd`, how `infernus.txd` reads once
/// punctuation is normalized) stands between spaces, and the line's own start
/// and end count as spaces: a phrase that began or ended the line was missed.
pub(in crate::planning::analysis) fn has_line_token(needle: LineNeedle<'_>) -> bool
{
    let line = needle.line;
    let token = needle.needle;
    return line
        .split_whitespace()
        .map(trim_name_edges)
        .any(|part| part == token)
        || format!(" {line} ").contains(&format!(" {token} "));
}
