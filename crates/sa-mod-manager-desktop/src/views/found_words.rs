//! What a search found stands out in the lines of a list, so that it is seen why
//! each of them is there.

use eframe::egui::{Color32, text::{LayoutJob, LayoutSection, TextFormat}};
use crate::capabilities::search_words::{SearchWords, is_a_beginning, is_left_out, plainly};
use std::ops::Range;

/// Whether every word of a search is in this text.
pub(super) fn is_found_in(search: &str, text: &str) -> bool
{
    let words = SearchWords::new(search);
    return !words.is_empty() && words.are_in(text);
}

/// The line with what `search` found in this ink: the words as they were typed where a
/// piece has them so, or else each by itself. The first piece of the line that has one
/// says why the line is there, so where it comes again it stays as it is. The line keeps
/// its width.
pub(super) fn with_found(mut line: LayoutJob, search: &str, ink: Color32) -> LayoutJob
{
    let typed = plainly(search.trim());
    if typed.is_empty()
    {
        return line;
    }
    let sections = std::mem::take(&mut line.sections);
    let in_section = |section: &LayoutSection, words: &str| return places_of(words, line.text.get(section.byte_range.clone()).unwrap_or_default());
    let is_whole = sections.iter().any(|section| return !in_section(section, &typed).is_empty());
    let mut left: Vec<String> = if is_whole { vec![typed] } else { SearchWords::new(&typed).iter().map(str::to_string).collect() };
    for section in sections
    {
        let mut places = Vec::new();
        left.retain(|word| {
            let found = in_section(&section, word);
            places.extend(found.iter().cloned());
            return found.is_empty();
        });
        if places.is_empty()
        {
            line.sections.push(section);
        }
        else
        {
            line.sections.extend(parted(&section, apart(places), ink));
        }
    }
    return line;
}

/// The places from left to right, without those that lie over the one before them.
fn apart(mut places: Vec<Range<usize>>) -> Vec<Range<usize>>
{
    places.sort_by_key(|place| return (place.start, std::cmp::Reverse(place.end)));
    let mut end = 0;
    places.retain(|place| {
        let is_free = place.start >= end;
        end = if is_free { place.end } else { end };
        return is_free;
    });
    return places;
}

/// A text for a line that may not have the room for all of it: from a few words before the
/// place where `search` is found, or all of it where that is near its beginning.
pub(super) fn from_what_was_found(text: &str, search: &str) -> String
{
    const NEAR: usize = 24;
    let typed = plainly(search.trim());
    let words = SearchWords::new(search);
    let of_words = || return words.iter().filter_map(|word| return Some(places_of(word, text).first()?.start)).min();
    let found = places_of(&typed, text).first().map(|place| return place.start).or_else(of_words).unwrap_or(0);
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

/// One piece of a line, parted at the places where something was found.
fn parted(section: &LayoutSection, found: Vec<Range<usize>>, ink: Color32) -> Vec<LayoutSection>
{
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
    return parts;
}

/// Where these small letters stand in a text, whatever its capitals, and a number only
/// where one begins.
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
        let length = length.filter(|_| return is_a_beginning(text, start, search));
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
        if is_left_out(letter) && place > 0
        {
            continue;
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
    fn several_words_are_marked_each_where_it_stands()
    {
        assert_eq!(shown(&with_found(line_of(&["Tag 36", "Ganton", "Tags"]), "ganton tag", Color32::RED)), ["[Tag]", " 36", "[Ganton]", "Tags"]);
        assert_eq!(shown(&with_found(line_of(&["Stunt jump 3", "Jump 13"]), "3 jump", Color32::RED)), ["Stunt ", "[jump]", " ", "[3]", "Jump 13"]);
        assert_eq!(shown(&with_found(line_of(&["Race of races"]), "race races", Color32::RED)), ["[Race]", " of ", "[races]"]);
        assert_eq!(shown(&with_found(line_of(&["Fisher's Lagoon"]), "fishers", Color32::RED)), ["[Fisher's]", " Lagoon"]);
        assert_eq!(shown(&with_found(line_of(&["Madd Dogg's"]), "dogg", Color32::RED)), ["Madd ", "[Dogg]", "'s"]);
        assert!(is_found_in("ganton tag", "Tag 36 in Ganton") && !is_found_in("ganton tag", "Tag 36"));
        assert_eq!(from_what_was_found("Get the list of its chop shop first, then look in the pre-Barrio streets.", "streets barrio"), "\u{2026}then look in the pre-Barrio streets.");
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
