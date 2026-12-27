//! Short text for small places: reasons as sentences and clipped cells.

/// A reason as a sentence of its own: with a capital first and one stop at the end.
pub(super) fn as_sentence(reason: &str) -> String
{
    let mut letters = reason.trim_end_matches('.').chars();
    let first: String = letters.next().map(|letter| return letter.to_uppercase().collect()).unwrap_or_default();
    return format!("{first}{}.", letters.as_str());
}

/// Shorten `text` to at most `max` characters with an ellipsis, so long free-text
/// cells cannot blow out a grid's width (full text stays available on hover).
pub(super) fn clip_text(text: &str, max: usize) -> String
{
    return if text.chars().count() > max
    {
        let mut clipped: String = text.chars().take(max.saturating_sub(1)).collect();
        clipped.push_str("...");
        clipped
    }
    else
    {
        text.to_string()
    };
}

/// `4 m`, `340 m` or `1.6 km`. Nothing where nobody says what the number counts: it
/// can order a list, and tells the reader nothing.
pub(super) fn distance_in_words(length: f64, is_in_metres: bool) -> Option<String>
{
    return is_in_metres.then(|| {
        return match length
        {
            // Rounded to tens, two places next to each other would be in one.
            _ if length < 9.5 => format!("{length:.0} m"),
            _ if length < 995.0 => format!("{:.0} m", (length / 10.0).round() * 10.0),
            _ => format!("{:.1} km", length / 1000.0),
        };
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_reason_becomes_a_sentence()
    {
        assert_eq!(as_sentence("the save holds 11"), "The save holds 11.");
        assert_eq!(as_sentence("Closed."), "Closed.");
    }
}
