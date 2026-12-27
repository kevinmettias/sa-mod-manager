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

/// `340 m` or `1.6 km`, and the bare number where nobody says what it counts.
pub(super) fn distance_in_words(length: f64, is_in_metres: bool) -> String
{
    return match length
    {
        _ if !is_in_metres => format!("{length:.0}"),
        _ if length < 995.0 => format!("{:.0} m", (length / 10.0).round() * 10.0),
        _ => format!("{:.1} km", length / 1000.0),
    };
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
