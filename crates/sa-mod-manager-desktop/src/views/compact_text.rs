//! Short text for small places: reasons as sentences and clipped cells.

use eframe::egui::{self, FontId, TextFormat, text::LayoutJob};
use crate::theme::{self, colors};
pub(super) use crate::capabilities::world_map::measures::distance_in_words;

/// A reason as a sentence of its own, without the backticks that a terminal shows
/// around a file name, and without the number that Windows gives an error.
pub(super) fn as_sentence(reason: &str) -> String
{
    return sa_mod_manager_engine::reporting::as_sentence(&without_error_numbers(&reason.replace('`', "")));
}

/// "The system cannot find the file specified. (os error 2)" says all of it before the
/// brackets.
fn without_error_numbers(reason: &str) -> String
{
    let mut parts = reason.split(" (os error ");
    let mut told = parts.next().unwrap_or_default().to_string();
    for part in parts
    {
        match part.split_once(')').filter(|(number, _)| return number.parse::<i32>().is_ok())
        {
            Some((_, rest)) => told.push_str(rest),
            None => told.extend([" (os error ", part]),
        }
    }
    return told;
}

/// The same words without the backticks around the names of commands and files, for
/// places that show only one kind of letters.
pub(super) fn plainly(text: &str) -> String
{
    return text.replace('`', "");
}

/// Why the items of a category are not known, as a sentence: the save has no record of
/// each, or the reason says itself that nothing is known.
pub(super) fn why_unknown(reason: &str) -> String
{
    return if reason.starts_with("not known") { as_sentence(reason) } else { as_sentence(&format!("not known one by one: {reason}")) };
}

/// Words with what stands between backticks set like something to type.
pub(super) fn with_commands(ui: &egui::Ui, text: &str) -> egui::text::LayoutJob
{
    let colors = colors(ui);
    let words = TextFormat::simple(FontId::proportional(theme::BODY_SIZE), colors.text);
    let command = TextFormat { background: colors.hovered, ..TextFormat::simple(FontId::monospace(theme::SMALL_SIZE), colors.text) };
    let mut job = LayoutJob::default();
    let parts: Vec<&str> = text.split('`').collect();
    // An odd one out begins a command that never ends, so it is no command.
    let is_paired = parts.len() % 2 == 1;
    for (index, part) in parts.into_iter().enumerate()
    {
        job.append(part, 0.0, if is_paired && index % 2 == 1 { command.clone() } else { words.clone() });
    }
    return job;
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
/// gives way. The same holds for what stands behind the brackets, as in
/// `Septic Avenger (Suburbs\u{2026}, level 1`, and behind a dot, as in
/// `The Master and\u{2026} \u{b7} 21.65%`. Any other name is left as it is, for its end
/// to be cut off.
pub(super) fn with_its_end(name: &str, fits: impl Fn(&str) -> bool) -> String
{
    let dot = name.rsplit_once('\u{b7}').map(|(front, _)| return front.trim_end().len());
    let end = dot.or_else(|| {
        return if name.ends_with(')') { name.rfind(" (") } else { name.rfind(')').and_then(|at| return at.checked_add(1)) };
    });
    let end = end.and_then(|at| return name.split_at_checked(at));
    let Some((front, end)) = end.filter(|_| return !fits(name)) else
    {
        return name.to_string();
    };
    return as_much_before(front, end, fits).unwrap_or_else(|| return name.to_string());
}

/// The same for a line that goes on behind the name: one without such an end loses its
/// last letters.
pub(super) fn shortened(name: &str, fits: impl Fn(&str) -> bool) -> String
{
    let kept = with_its_end(name, &fits);
    return if fits(&kept) { kept } else { as_much_before(name, "", fits).unwrap_or(kept) };
}

/// As many letters of the front as `fits` with this end, unless that leaves too few.
fn as_much_before(front: &str, end: &str, fits: impl Fn(&str) -> bool) -> Option<String>
{
    let letters: Vec<char> = front.chars().collect();
    let kept = |count: usize| {
        let front: String = letters.iter().take(count).collect();
        return format!("{}\u{2026}{end}", front.trim_end());
    };
    let counts: Vec<usize> = (LEAST_OF_NAME..=letters.len()).collect();
    let fitting = counts.partition_point(|count| return fits(&kept(*count)));
    let most = fitting.checked_sub(1).and_then(|last| return counts.get(last));
    return most.map(|count| return kept(*count));
}

/// Whether a text of one line in this font needs no more than `room`.
pub(super) fn fits_in(fonts: &egui::text::Fonts, font: &egui::FontId, room: f32) -> impl Fn(&str) -> bool
{
    return move |text| {
        let line = fonts.layout_no_wrap(text.to_string(), font.clone(), egui::Color32::PLACEHOLDER);
        return line.size().x <= room;
    };
}

/// A piece of a line: its words, then shorter ones for a line without the room.
pub(super) struct Piece
{
    wordings: Vec<String>,
    font: egui::FontId,
    color: egui::Color32,
}

impl Piece
{
    pub(super) fn new(words: impl Into<String>, font: &egui::FontId, color: egui::Color32) -> Self
    {
        return Self { wordings: vec![words.into()], font: font.clone(), color };
    }

    pub(super) fn or_shorter(mut self, words: impl Into<String>) -> Self
    {
        self.wordings.push(words.into());
        return self;
    }

    /// How wide it is when nothing of it is left out.
    pub(super) fn width(&self, fonts: &egui::text::Fonts) -> f32
    {
        return self.wordings.first().map_or(0.0, |words| return self.width_of(fonts, words));
    }

    fn width_of(&self, fonts: &egui::text::Fonts, words: &str) -> f32
    {
        return fonts.layout_no_wrap(words.to_string(), self.font.clone(), self.color).size().x;
    }

    /// The piece on its own in a column: the longest of its wordings that has the room, or
    /// else the shortest cut off at its end. Nothing where too little of it would be left.
    pub(super) fn in_column(&self, fonts: &egui::text::Fonts, room: f32) -> Option<egui::text::LayoutJob>
    {
        let fitting = self.wordings.iter().find(|words| return self.width_of(fonts, words) <= room);
        let words = fitting.or_else(|| return self.wordings.last().filter(|_| return room >= LEAST_CUT))?;
        let mut line = egui::text::LayoutJob::simple_singleline(words.clone(), self.font.clone(), self.color);
        if fitting.is_none()
        {
            line.wrap = egui::text::TextWrapping::truncate_at_width(room);
        }
        return Some(line);
    }
}

/// With less room than this, too little of a word is left to tell what it is.
const LEAST_CUT: f32 = 60.0;

/// One line of pieces with a gap between them, the most important first. What
/// does not fit is left out whole, for half a word says nothing; only the first
/// piece is cut off at its end.
pub(super) fn line_of_pieces(fonts: &egui::text::Fonts, room: f32, gap: f32, pieces: &[Piece]) -> egui::text::LayoutJob
{
    let mut line = egui::text::LayoutJob::default();
    let mut taken = 0.0_f32;
    for piece in pieces
    {
        let before = if line.is_empty() { 0.0 } else { gap };
        let wide = |words: &String| return fonts.layout_no_wrap(words.clone(), piece.font.clone(), piece.color).size().x;
        let fitting = piece.wordings.iter().map(|words| return (words, wide(words))).find(|(_, wide)| return taken + before + wide <= room);
        let format = egui::TextFormat::simple(piece.font.clone(), piece.color);
        match (fitting, piece.wordings.last())
        {
            (Some((words, wide)), _) =>
            {
                line.append(words, before, format);
                taken += before + wide;
            }
            (None, Some(shortest)) if line.is_empty() =>
            {
                line.append(shortest, 0.0, format);
                line.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
                break;
            }
            (None, _) => {}
        }
    }
    return line;
}

/// Whether the name of an item says who gives it, as in `Roman: Roman's Sorrow`
/// or where it is named after the person alone.
pub(super) fn is_named_after(name: &str, person: &str) -> bool
{
    return name.strip_prefix(person).is_some_and(|rest| return rest.is_empty() || rest.starts_with(':'));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn what_can_be_typed_is_set_apart()
    {
        egui::__run_test_ui(|ui| {
            let job = with_commands(ui, "Make one: `backup create`.");
            assert_eq!(job.text, "Make one: backup create.");
            let fonts: Vec<bool> = job.sections.iter().map(|part| return part.format.font_id.family == egui::FontFamily::Monospace).collect();
            assert_eq!(fonts, [false, true, false]);
            let odd = with_commands(ui, "It`s one alone");
            assert!(odd.sections.iter().all(|part| return part.format.font_id.family == egui::FontFamily::Proportional));
        });
        assert_eq!(plainly("Run `recover`."), "Run recover.");
    }

    #[test]
    fn a_reason_of_windows_is_told_without_its_number()
    {
        let missing = "the save D:/a.b cannot be read: The system cannot find the file specified. (os error 2)";
        assert_eq!(as_sentence(missing), "The save D:/a.b cannot be read: The system cannot find the file specified.");
        assert_eq!(as_sentence("Access is denied. (os error 5); `backup` was left"), "Access is denied.; backup was left.");
        assert_eq!(as_sentence("a name (os error x) that only looks like it"), "A name (os error x) that only looks like it.");
    }

    #[test]
    fn a_name_that_begins_with_the_giver_tells_who_it_is()
    {
        assert!(is_named_after("Roman: Roman's Sorrow", "Roman") && is_named_after("Brian Meech", "Brian Meech"));
        assert!(!is_named_after("Faustin: Russian Revolution", "Dimitri"));
        assert!(!is_named_after("Romance", "Roman"), "a word that only begins alike");
    }

    #[test]
    fn a_piece_without_room_is_left_out_whole()
    {
        let context = egui::Context::default();
        let font = egui::FontId::proportional(12.0);
        let _frame = context.run(egui::RawInput::default(), |context| {
            context.fonts(|fonts| {
                let piece = |words: &str| return Piece::new(words, &font, egui::Color32::WHITE);
                let wide = |words: &str| return fonts.layout_no_wrap(words.to_string(), font.clone(), egui::Color32::WHITE).size().x;
                let pieces = [piece("6 missing"), piece("1 now"), piece("extra content").or_shorter("extra"), piece("!")];
                let line = |room: f32| return line_of_pieces(fonts, room, 9.0, &pieces);

                assert_eq!(line(500.0).text, "6 missing1 nowextra content!");
                let short = wide("6 missing") + wide("1 now") + wide("extra") + 18.5;
                assert_eq!(line(short).text, "6 missing1 nowextra");
                assert_eq!(line(wide("6 missing") + wide("!") + 9.5).text, "6 missing!", "a later piece that fits stays");
                let cut = line(wide("6 mi"));
                assert_eq!(cut.text, "6 missing");
                assert_eq!(cut.wrap.max_rows, 1, "nothing but the first is cut off");
            });
        });
    }

    #[test]
    fn a_piece_in_a_column_is_shortened_before_it_is_cut_off()
    {
        let context = egui::Context::default();
        let font = egui::FontId::proportional(12.0);
        let _frame = context.run(egui::RawInput::default(), |context| {
            context.fonts(|fonts| {
                let piece = Piece::new("until the end of the whole story", &font, egui::Color32::WHITE).or_shorter("until the very end");
                let line = |room: f32| return piece.in_column(fonts, room).map(|line| return (line.text, line.wrap.max_rows));
                let whole = piece.width(fonts);
                assert_eq!(line(whole).map(|(text, _)| return text).as_deref(), Some("until the end of the whole story"));
                assert_eq!(line(whole - 1.0).map(|(text, _)| return text).as_deref(), Some("until the very end"));
                assert_eq!(line(LEAST_CUT), Some(("until the very end".to_string(), 1)), "cut off at its end");
                assert_eq!(line(LEAST_CUT - 1.0), None);
            });
        });
    }

    #[test]
    fn a_long_name_keeps_the_brackets_at_its_end()
    {
        let in_room = |name: &str, room: usize| return with_its_end(name, |text| return text.chars().count() <= room);
        let jump = "Mulholland Intersection (jump 57)";
        assert_eq!(in_room(jump, 33), jump, "it fits");
        assert_eq!(in_room(jump, 24), "Mulholland In\u{2026} (jump 57)");
        assert_eq!(in_room(jump, 13), jump, "nothing of the name would be left");
        let level = "Septic Avenger (Suburbs Expansion), level 1";
        assert_eq!(in_room(level, 43), level, "it fits");
        assert_eq!(in_room(level, 30), "Septic Avenger (Subu\u{2026}, level 1", "what stands behind the brackets tells the levels apart");
        let save = "The Master and the Molotov  \u{b7}  21.65%";
        assert_eq!(in_room(save, 27), "The Master and\u{2026}  \u{b7}  21.65%", "how far a save is tells it from the others");
        let plain = "A long name without an end of its own";
        assert_eq!(in_room(plain, 10), plain);
        let before_more = |name: &str, room: usize| return shortened(name, |text| return text.chars().count() <= room);
        assert_eq!((before_more(plain, 10), before_more(plain, 37)), ("A long na\u{2026}".to_string(), plain.to_string()));
        assert_eq!(before_more(save, 27), in_room(save, 27));
    }

    #[test]
    fn a_reason_says_once_that_something_is_not_known()
    {
        assert_eq!(why_unknown("the save stores only a count"), "Not known one by one: the save stores only a count.");
        assert_eq!(why_unknown("not known here, as there is no `side.dat` beside this save"), "Not known here, as there is no side.dat beside this save.");
    }

    #[test]
    fn a_reason_becomes_a_sentence()
    {
        assert_eq!(as_sentence("the save holds 11"), "The save holds 11.");
        assert_eq!(as_sentence("Closed."), "Closed.");
    }
}
