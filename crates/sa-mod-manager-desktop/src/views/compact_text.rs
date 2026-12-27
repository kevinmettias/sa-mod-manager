//! Short text for small places: reasons as sentences and clipped cells.

pub(super) use crate::capabilities::world_map::measures::distance_in_words;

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

/// The fewest letters of a name that are worth keeping before its end.
const LEAST_OF_NAME: usize = 4;

/// A name of a list in `room`: `Mulholland Inters\u{2026} (stunt jump 57)`. What stands
/// in brackets at its end tells it from its neighbours, so the middle gives way.
/// Any other name is left as it is, for its end to be cut off.
pub(super) fn with_its_end(name: &str, room: f32, width_of: impl Fn(char) -> f32) -> String
{
    let wide = |text: &str| return text.chars().map(&width_of).sum::<f32>();
    let end = name.rfind(" (").filter(|_| return name.ends_with(')')).and_then(|at| return name.split_at_checked(at));
    let Some((front, end)) = end.filter(|_| return wide(name) > room) else
    {
        return name.to_string();
    };
    let mut left = room - wide(end) - width_of('\u{2026}');
    let fits = |letter: &char| {
        left -= width_of(*letter);
        return left >= 0.0;
    };
    let kept: String = front.chars().take_while(fits).collect();
    if kept.chars().count() < LEAST_OF_NAME
    {
        return name.to_string();
    }
    return format!("{}\u{2026}{end}", kept.trim_end());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_long_name_keeps_the_brackets_at_its_end()
    {
        let in_room = |name: &str, room: f32| return with_its_end(name, room, |_| return 1.0);
        let jump = "Mulholland Intersection (jump 57)";
        assert_eq!(in_room(jump, 33.0), jump, "it fits");
        assert_eq!(in_room(jump, 24.0), "Mulholland In\u{2026} (jump 57)");
        assert_eq!(in_room(jump, 13.0), jump, "nothing of the name would be left");
        let plain = "A long name without an end of its own";
        assert_eq!(in_room(plain, 10.0), plain);
    }

    #[test]
    fn a_reason_becomes_a_sentence()
    {
        assert_eq!(as_sentence("the save holds 11"), "The save holds 11.");
        assert_eq!(as_sentence("Closed."), "Closed.");
    }
}
