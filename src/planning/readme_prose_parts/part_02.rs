
/// The first download link in an instruction line or its wrapped continuation.
/// A line that tells the user to install something it does not ship, and points
/// at a URL, is an external download rather than a package copy.
pub(crate) fn external_download_url(line: &str, continuation: Option<&str>) -> Option<String>
{
    let mut text = line.to_string();
    if let Some(continuation) = continuation
    {
        text.push(' ');
        text.push_str(continuation);
    }
    for word in text.split_whitespace()
    {
        let cleaned = without_trailing_punctuation(word.trim_start_matches(|character: char| !is_url_character(character)));
        let lower = cleaned.to_ascii_lowercase();
        if lower.starts_with("https://") || lower.starts_with("http://")
        {
            return Some(cleaned.to_string());
        }
    }
    return None;
}

/// Punctuation a link may hold beside letters and digits.
const URL_PUNCTUATION: &str = ":/.-_?=&";
/// Punctuation that ends a sentence; some of it may sit inside a link, but
/// at its end it is the sentence's.
const SENTENCE_END: &str = ".,:;!?";

/// A link without the sentence around its end: closing punctuation, quotes
/// and a bracket the link did not open. `.` and `?` may sit inside a URL but
/// end one only as the sentence's; a link's own `(…)` keeps its `)`.
fn without_trailing_punctuation(word: &str) -> &str
{
    let mut end = word;
    while let Some(last) = end.chars().next_back()
    {
        let closes_own_bracket = last == ')' && end.matches('(').count() >= end.matches(')').count();
        let belongs_to_link = is_url_character(last) && !SENTENCE_END.contains(last);
        if closes_own_bracket || belongs_to_link
        {
            break;
        }
        let Some(shorter) = end.strip_suffix(last) else {
            break;
        };
        end = shorter;
    }
    return end;
}

/// Words that ask the reader to make a new folder for the content.
const CREATED_FOLDER_MARKERS: [&str; 8] = [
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
fn created_folder_name(line: &str) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    let end = CREATED_FOLDER_MARKERS
        .iter()
        .find_map(|marker| lower.find(marker).map(|start| start + marker.len()))?;
    let rest = line.get(end..)?.trim_start();
    let name = leading_name(rest).trim();
    let is_path_like = name.contains(['/', '\\']) || name == "." || name == "..";
    return (!name.is_empty() && !is_path_like).then(|| name.to_string());
}

/// The quoted span a text starts with, or its first word without trailing
/// punctuation.
fn leading_name(text: &str) -> &str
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

fn is_url_character(character: char) -> bool
{
    return character.is_alphanumeric() || URL_PUNCTUATION.contains(character);
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
}
