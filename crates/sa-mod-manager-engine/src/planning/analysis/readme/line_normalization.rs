//! Normalizes a readme line for matching: case, punctuation and link words.


pub(in crate::planning::analysis) fn normalize_readme_line(line: &str) -> String
{
    // A URL is a link, never an install path: its words ("modloader",
    // "dlcpacks") must not be read as a destination. Strip whole URL tokens
    // before word matching; the raw line stays as the instruction evidence.
    let text = line
        .split_whitespace()
        .filter(|word| !is_url_word(word))
        .collect::<Vec<_>>()
        .join(" ");
    return text.replace('\\', "/")
        .replace(
            [
                '"', '\'', '`', '\u{201c}', '\u{201d}', '\u{2018}', '\u{2019}',
            ],
            "",
        )
        .replace(['*', '\u{2022}', '\u{25e6}', '\u{25aa}', '\u{25ab}'], " ")
        .replace(['-', '\u{2013}', '\u{2014}', '\u{2192}', '\u{21d2}'], " ")
        .replace(
            [
                ':', ';', ',', '.', '(', ')', '[', ']', '{', '}', '<', '>', '_',
            ],
            " ",
        )
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

/// The line with link tokens removed but its punctuation intact: a literal
/// path keeps its file extension (`anim.img`), while a URL can still never
/// masquerade as a destination.
pub(in crate::planning::analysis) fn strip_url_words(line: &str) -> String
{
    return line
        .split_whitespace()
        .filter(|word| !is_url_word(word))
        .collect::<Vec<_>>()
        .join(" ");
}

pub(in crate::planning::analysis) fn is_url_word(word: &str) -> bool
{
    let lower = word.to_ascii_lowercase();
    return lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("www.");
}
