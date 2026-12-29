//! What a search found stands out in the lines of a list, so that it is seen why
//! each of them is there.

use eframe::egui::{Color32, text::{LayoutJob, LayoutSection, TextFormat}};
use std::ops::Range;

/// Whether a search finds something in this text.
pub(super) fn is_found_in(search: &str, text: &str) -> bool
{
    let search = search.trim().to_lowercase();
    return !search.is_empty() && !places_of(&search, text).is_empty();
}

/// The line with what `search` found in this ink. The first piece of the line that has
/// it says why the line is there, so what comes behind that stays as it is. The line
/// keeps its width.
pub(super) fn with_found(mut line: LayoutJob, search: &str, ink: Color32) -> LayoutJob
{
    let search = search.trim().to_lowercase();
    if search.is_empty()
    {
        return line;
    }
    let mut is_told = false;
    for section in std::mem::take(&mut line.sections)
    {
        match parted(&line.text, &section, &search, ink).filter(|_| return !is_told)
        {
            Some(parts) =>
            {
                is_told = true;
                line.sections.extend(parts);
            }
            None => line.sections.push(section),
        }
    }
    return line;
}

/// A text for a line that may not have the room for all of it: from a few words before the
/// place where `search` is found, or all of it where that is near its beginning.
pub(super) fn from_what_was_found(text: &str, search: &str) -> String
{
    const NEAR: usize = 24;
    let found = places_of(&search.trim().to_lowercase(), text).first().map_or(0, |place| return place.start);
    let before = text.get(..found).unwrap_or_default();
    let few = before.char_indices().rev().nth(NEAR).map(|(place, _)| return place);
    let word = few.map(|few| {
        let space = text.get(few..found).and_then(|before| return before.find(' '));
        return space.map_or(found, |space| return few.saturating_add(space).saturating_add(1));
    });
    return match word.and_then(|word| return text.get(word..))
    {
        Some(rest) => format!("\u{2026}{rest}"),
        None => text.to_string(),
    };
}

/// One piece of a line, parted where something was found. None where nothing was.
fn parted(text: &str, section: &LayoutSection, search: &str, ink: Color32) -> Option<Vec<LayoutSection>>
{
    let found = places_of(search, text.get(section.byte_range.clone()).unwrap_or_default());
    if found.is_empty()
    {
        return None;
    }
    let LayoutSection { leading_space, byte_range, format } = section;
    let marked = TextFormat { color: ink, ..format.clone() };
    let mut parts = Vec::new();
    let mut from = byte_range.start;
    let mut add = |until: usize, format: &TextFormat| {
        if until > from
        {
            let leading_space = if parts.is_empty() { *leading_space } else { 0.0 };
            parts.push(LayoutSection { leading_space, byte_range: from..until, format: format.clone() });
            from = until;
        }
    };
    for place in found
    {
        add(byte_range.start.saturating_add(place.start), format);
        add(byte_range.start.saturating_add(place.end), &marked);
    }
    add(byte_range.end, format);
    return Some(parts);
}

/// Where these small letters stand in a text, whatever its capitals.
fn places_of(search: &str, text: &str) -> Vec<Range<usize>>
{
    let mut places: Vec<Range<usize>> = Vec::new();
    for (start, _) in text.char_indices()
    {
        if places.last().is_some_and(|last| return start < last.end)
        {
            continue;
        }
        let length = text.get(start..).and_then(|rest| return length_at_the_start(search, rest));
        places.extend(length.map(|length| return start..start.saturating_add(length)));
    }
    return places;
}

/// How much of the text these small letters are, where it begins with them.
fn length_at_the_start(search: &str, text: &str) -> Option<usize>
{
    let mut left = search;
    for (place, letter) in text.char_indices()
    {
        if left.is_empty()
        {
            return Some(place);
        }
        left = left.strip_prefix(letter.to_lowercase().collect::<String>().as_str())?;
    }
    return left.is_empty().then_some(text.len());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::FontId;

    /// The pieces of a line, those that were found in brackets.
    fn shown(line: &LayoutJob) -> Vec<String>
    {
        let piece = |section: &LayoutSection| {
            let text = line.text.get(section.byte_range.clone()).unwrap_or_default();
            return if section.format.color == Color32::RED { format!("[{text}]") } else { text.to_string() };
        };
        return line.sections.iter().map(piece).collect();
    }

    #[test]
    fn a_long_text_is_told_from_a_few_words_before_what_was_found()
    {
        let text = "Get the list of its chop shop first, then look in the pre-Barrio streets.";
        assert_eq!(from_what_was_found(text, "barrio"), "\u{2026}then look in the pre-Barrio streets.");
        assert_eq!(from_what_was_found("Averylongnamewithoutanyspaceinit", "init"), "\u{2026}init", "never past what was found");
        assert_eq!(from_what_was_found(text, "the LIST"), text, "it is near the beginning");
        assert_eq!(from_what_was_found(text, "yacht"), text);
    }

    fn line_of(pieces: &[&str]) -> LayoutJob
    {
        let mut line = LayoutJob::default();
        for piece in pieces
        {
            line.append(piece, 9.0, TextFormat::simple(FontId::proportional(14.0), Color32::WHITE));
        }
        return line;
    }

    #[test]
    fn the_first_piece_that_has_it_is_marked()
    {
        let found = with_found(line_of(&["Car race (Raceway)", "Races"]), " Race ", Color32::RED);
        assert_eq!(shown(&found), ["Car ", "[race]", " (", "[Race]", "way)", "Races"]);
        assert_eq!(found.text, "Car race (Raceway)Races");
        let spaces: Vec<bool> = found.sections.iter().map(|section| return section.leading_space > 0.0).collect();
        assert_eq!(spaces, [true, false, false, false, false, true], "the gap stands before a piece once");
        assert_eq!(shown(&with_found(line_of(&["8-Track", "Races", "Race"]), "races", Color32::RED)), ["8-Track", "[Races]", "Race"]);
        assert!(is_found_in(" RACE", "Embrace") && !is_found_in(" ", "Embrace"));
    }

    #[test]
    fn nothing_is_marked_across_two_pieces_or_without_a_search()
    {
        assert_eq!(shown(&with_found(line_of(&["Car", "race"]), "carrace", Color32::RED)), ["Car", "race"]);
        assert_eq!(shown(&with_found(line_of(&["Car", "race"]), "  ", Color32::RED)), ["Car", "race"]);
    }

    #[test]
    fn letters_of_more_than_one_byte_stay_whole()
    {
        assert_eq!(shown(&with_found(line_of(&["Caf\u{e9} \u{c9}lan"]), "\u{e9}", Color32::RED)), ["Caf", "[\u{e9}]", " ", "[\u{c9}]", "lan"]);
        assert_eq!(shown(&with_found(line_of(&["aaa"]), "aa", Color32::RED)), ["[aa]", "a"]);
    }
}
