//! Short text for small places: reasons as sentences and clipped cells.

use eframe::egui;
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

/// A name of a list that `fits` its room: `Mulholland Inters\u{2026} (stunt jump 57)`.
/// What stands in brackets at its end tells it from its neighbours, so the middle
/// gives way. Any other name is left as it is, for its end to be cut off.
pub(super) fn with_its_end(name: &str, fits: impl Fn(&str) -> bool) -> String
{
    let end = name.rfind(" (").filter(|_| return name.ends_with(')')).and_then(|at| return name.split_at_checked(at));
    let Some((front, end)) = end.filter(|_| return !fits(name)) else
    {
        return name.to_string();
    };
    let letters: Vec<char> = front.chars().collect();
    let kept = |count: usize| {
        let front: String = letters.iter().take(count).collect();
        return format!("{}\u{2026}{end}", front.trim_end());
    };
    let counts: Vec<usize> = (LEAST_OF_NAME..=letters.len()).collect();
    let fitting = counts.partition_point(|count| return fits(&kept(*count)));
    let most = fitting.checked_sub(1).and_then(|last| return counts.get(last));
    return most.map_or_else(|| return name.to_string(), |count| return kept(*count));
}

/// Whether a text of one line in this font needs no more than `room`.
pub(super) fn fits_in(fonts: &egui::text::Fonts, font: &egui::FontId, room: f32) -> impl Fn(&str) -> bool
{
    return move |text| {
        let line = fonts.layout_no_wrap(text.to_string(), font.clone(), egui::Color32::PLACEHOLDER);
        return line.size().x <= room;
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_long_name_keeps_the_brackets_at_its_end()
    {
        let in_room = |name: &str, room: usize| return with_its_end(name, |text| return text.chars().count() <= room);
        let jump = "Mulholland Intersection (jump 57)";
        assert_eq!(in_room(jump, 33), jump, "it fits");
        assert_eq!(in_room(jump, 24), "Mulholland In\u{2026} (jump 57)");
        assert_eq!(in_room(jump, 13), jump, "nothing of the name would be left");
        let plain = "A long name without an end of its own";
        assert_eq!(in_room(plain, 10), plain);
    }

    #[test]
    fn a_reason_becomes_a_sentence()
    {
        assert_eq!(as_sentence("the save holds 11"), "The save holds 11.");
        assert_eq!(as_sentence("Closed."), "Closed.");
    }
}
