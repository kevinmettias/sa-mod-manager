//! Picking a readme's title line and first descriptive paragraph.

use super::{is_readme_title_shaped, is_prose_shaped, is_instruction_shaped, humanize_mod_name};

/// Prose-detection heuristics for a readme's first paragraphs.
pub(super) const README_LINE_LIMIT: usize = 50;

pub(super) const MIN_PROSE_CHARS: usize = 20;

pub(super) const MIN_PARAGRAPH_LINES: usize = 6;

pub(super) const MIN_DESCRIPTION_CHARS: usize = 30;

pub(super) const MIN_WORD_CHARS: usize = 3;

pub(super) const MIN_LONG_WORD_CHARS: usize = 4;

pub(super) fn first_readme_title(text: &str) -> Option<String>
{
    for line in text.lines().take(README_LINE_LIMIT)
    {
        let line = line.trim().trim_start_matches('#').trim();
        if !is_readme_title_shaped(line)
        {
            continue;
        }
        return Some(line.to_string());
    }
    return None;
}

pub(super) fn first_readme_paragraph(text: &str) -> Option<String>
{
    let mut paragraph: Vec<&str> = Vec::new();
    for line in text.lines()
    {
        let trimmed = line.trim();
        if trimmed.is_empty()
        {
            if !paragraph.is_empty()
            {
                break;
            }
            continue;
        }
        if !is_prose_shaped(trimmed, MIN_PROSE_CHARS)
        {
            if !paragraph.is_empty()
            {
                break;
            }
            continue;
        }
        let lower = trimmed.to_lowercase();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if is_instruction_shaped(&lower)
            || lower.starts_with("installation")
            || lower.starts_with("install")
            || lower.starts_with("how to")
            || lower.starts_with("requirements")
            || lower.starts_with("credits")
            || lower.starts_with("texturas")
            || lower.starts_with("authors")
            || lower.starts_with("version")
            || lower.starts_with("download")
        {
            if paragraph.is_empty()
            {
                continue;
            }
            break;
        }
        paragraph.push(trimmed);
        if paragraph.len() >= MIN_PARAGRAPH_LINES
        {
            break;
        }
    }
    let text = paragraph.join(" ");
    return if text.chars().count() >= MIN_DESCRIPTION_CHARS {
        Some(text)
    } else {
        None
    };
}

/// A readme heading from an unrelated section ("White Vest", "Pack: Firefly")
/// is worse than the archive's own name. Keep it only when it shares a
/// meaningful word with the generated id, which is derived from the package
/// the owner actually downloaded.
pub(super) fn is_title_mod_id_match(title: &str, mod_id: &str) -> bool
{
    let id = humanize_mod_name(mod_id).to_lowercase();
    let title = title.to_lowercase();
    return title
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.len() >= MIN_WORD_CHARS)
        .any(|word| id.contains(word))
        || id
            .split_whitespace()
            .filter(|word| word.len() >= MIN_LONG_WORD_CHARS)
            .any(|word| title.contains(word));
}
