//! Picking a readme's title line and first descriptive paragraph.

use super::{humanize_mod_name, is_instruction_shaped, is_prose_shaped, is_readme_title_shaped};

/// Prose-detection heuristics for a readme's first paragraphs.
pub(super) const README_LINE_LIMIT: usize = 50;

pub(super) const MIN_PROSE_CHARS: usize = 20;

pub(super) const MIN_PARAGRAPH_LINES: usize = 6;

pub(super) const MIN_DESCRIPTION_CHARS: usize = 30;

pub(super) const MIN_WORD_CHARS: usize = 3;

pub(super) const MIN_LONG_WORD_CHARS: usize = 4;

/// Headings of the part that tells how a mod is installed and used, and those
/// of the part that tells what it is. In lower case.
const HOW_TO_HEADINGS: [&str; 14] = [
    "changelog", "changes", "commands", "controls", "how to", "install", "instala", "instru", "known issues", "notes", "usage", "установка",
    "инструкция", "anleitung",
];
const ABOUT_HEADINGS: [&str; 9] =
    ["about", "beschreibung", "descri", "features", "information", "overview", "sobre", "what", "описание"];

/// Beginnings of lines that belong to another part than the description, in
/// lower case: what it needs, who made it, and thanks to them.
const OTHER_BEGINNINGS: [&str; 15] = [
    "authors", "credits", "download", "gracias", "how to", "install", "obrigad", "requirements", "special thanks", "texturas", "thank you",
    "thanks", "version", "спасибо", "благодар",
];

/// `Sign model: Name of a studio`: after its colon such a line has no more words.
const LABELLED_WORDS: usize = 6;

/// A heading has no more words than this.
const HEADING_WORDS: usize = 3;

/// What the part of a readme below a heading is about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReadmePart
{
    HowTo,
    About,
}

/// `------- Instructions:`: which part of the readme begins here. A line that
/// goes on after its colon is no heading.
fn part_begun_by(line: &str) -> Option<ReadmePart>
{
    let words = line.trim_matches(|letter: char| return !letter.is_alphanumeric()).to_lowercase();
    if words.contains(':') || words.split_whitespace().count() > HEADING_WORDS
    {
        return None;
    }
    let is_one_of = |headings: &[&str]| return headings.iter().any(|heading| return words.starts_with(heading));
    return match (is_one_of(&HOW_TO_HEADINGS), is_one_of(&ABOUT_HEADINGS))
    {
        (true, _) => Some(ReadmePart::HowTo),
        (false, true) => Some(ReadmePart::About),
        (false, false) => None,
    };
}

/// A line without the marks of a heading, and without the `Mod: ` before a name.
fn unmarked(line: &str) -> &str
{
    let line = line.trim().trim_start_matches('#').trim();
    return line.strip_prefix("Mod: ").unwrap_or(line);
}

/// What a line says of the mod itself: all of it, what follows `Description: `,
/// or nothing when it names somebody or something else.
fn told_of_the_mod(line: &str) -> Option<&str>
{
    let Some((label, rest)) = line.split_once(": ") else {
        return Some(line);
    };
    if part_begun_by(label) == Some(ReadmePart::About)
    {
        return Some(rest.trim());
    }
    return (rest.split_whitespace().count() > LABELLED_WORDS).then_some(line);
}

pub(super) fn first_readme_title(text: &str) -> Option<String>
{
    let written = text.lines().take(README_LINE_LIMIT).map(unmarked).filter(|line| return !line.is_empty());
    for (place, line) in written.enumerate()
    {
        // Further down, a colon parts a label from what it is about.
        if !is_readme_title_shaped(line) || (place > 0 && line.contains(": "))
        {
            continue;
        }
        return Some(line.to_string());
    }
    return None;
}

/// The first paragraph that tells what a mod is; none when the readme only tells
/// how to install it, for a piece of that says nothing in a list of mods.
/// `title` is known already and is no description.
pub(super) fn first_readme_paragraph(text: &str, title: Option<&str>) -> Option<String>
{
    let mut paragraph: Vec<&str> = Vec::new();
    let mut part = ReadmePart::About;
    let mut is_after_text = false;
    for line in text.lines()
    {
        let trimmed = line.trim();
        // The rest of a sentence, or of a list set in, whose beginning was left out.
        let is_rest = is_after_text
            && paragraph.is_empty()
            && (line.starts_with(char::is_whitespace) || trimmed.starts_with(char::is_lowercase));
        is_after_text = !trimmed.is_empty();
        if let Some(begun) = part_begun_by(trimmed)
        {
            if !paragraph.is_empty()
            {
                break;
            }
            part = begun;
            continue;
        }
        if part == ReadmePart::HowTo || is_rest || (paragraph.is_empty() && title == Some(unmarked(trimmed)))
        {
            continue;
        }
        let trimmed = if paragraph.is_empty() { told_of_the_mod(trimmed).unwrap_or_default() } else { trimmed };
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
        if is_instruction_shaped(&lower) || OTHER_BEGINNINGS.iter().any(|beginning| return lower.starts_with(beginning))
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
