//! Download links on an instruction line or its wrapped continuation.

/// Whether a trimmed line is only a download link (or begins with one), so a
/// URL on the line after an instruction continues that instruction.
pub(crate) fn is_download_link_line(line: &str) -> bool
{
    let lower = line.trim().to_ascii_lowercase();
    return lower.starts_with("http://") || lower.starts_with("https://");
}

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

fn is_url_character(character: char) -> bool
{
    return character.is_alphanumeric() || URL_PUNCTUATION.contains(character);
}
