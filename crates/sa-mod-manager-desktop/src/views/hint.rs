//! What is said about a thing under the pointer: what it is and does, why that
//! helps, and when it is wanted. Every page explains itself with this one card, so
//! that a reader finds the same answer in the same place everywhere. The words are
//! in [`super::hints`], page by page.

use eframe::egui::{self, vec2};
use std::borrow::Cow;
use super::fact_table::{HINT_WIDTH as FACTS_WIDTH, row, value, warning_ink};
use super::finder::key_cap;
use super::super::theme::{self, colors};

pub(crate) mod log;

/// The card is no wider than this, which makes lines of a length that is read easily.
const CARD_WIDTH: f32 = 380.0;
/// Free at both sides of it in a window that is hardly wider.
const FREE_BESIDE: f32 = 24.0;

/// Under this name the window keeps which of the things under the pointer speaks.
const INNERMOST: &str = "innermost_hint";

/// Under this name the window keeps whether only the names are wanted.
const NAMES_ONLY: &str = "hints_say_names_only";

/// Everything there is to say about one thing. The words belong to the thing and
/// not to what it shows right now, which [`Said`] adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hint
{
    /// What it is called, in the words that stand on it where it has some.
    pub(crate) name: &'static str,
    /// What it is, and what it does when it is used.
    pub(crate) what: &'static str,
    /// What it is good for.
    pub(crate) why: &'static str,
    /// The moment to reach for it.
    pub(crate) when: &'static str,
    /// The keys that do the same; empty for none.
    pub(crate) keys: &'static str,
}

impl Hint
{
    /// With how it stands now: what is chosen, or what a click would do here.
    pub(crate) fn now<'a>(&'a self, now: impl Into<Cow<'a, str>>) -> Said<'a>
    {
        return Said::from(self).now(now);
    }

    /// With the reason why it cannot be used at the moment.
    pub(crate) fn refused<'a>(&'a self, why_not: impl Into<Cow<'a, str>>) -> Said<'a>
    {
        return Said::from(self).refused(why_not);
    }

    /// Under the name of the one thing it is about, such as a mod or a district.
    pub(crate) fn named<'a>(&'a self, name: impl Into<Cow<'a, str>>) -> Said<'a>
    {
        return Said::from(self).named(name);
    }

    /// With what there is to say about this one of many, such as what a category holds.
    pub(crate) fn about<'a>(&'a self, about: impl Into<Cow<'a, str>>) -> Said<'a>
    {
        return Said::from(self).about(about);
    }
}

/// A hint with what holds at the moment, or plain words where there is nothing to
/// explain, such as the whole of a path that is cut off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said<'a>
{
    name: Cow<'a, str>,
    hint: Option<&'a Hint>,
    keys: Cow<'a, str>,
    about: Option<Cow<'a, str>>,
    now: Option<Cow<'a, str>>,
    refused: Option<Cow<'a, str>>,
}

impl<'a> Said<'a>
{
    pub(crate) fn name(&self) -> &str
    {
        return &self.name;
    }

    /// Whether it says more than a name.
    fn explains(&self) -> bool
    {
        return self.hint.is_some() || self.about.is_some() || self.now.is_some() || self.refused.is_some();
    }

    /// Nothing is said where this is empty, so that a caller needs no case for it.
    pub(crate) fn now(mut self, now: impl Into<Cow<'a, str>>) -> Self
    {
        self.now = Some(now.into()).filter(|now| return !now.trim().is_empty());
        return self;
    }

    pub(crate) fn about(mut self, about: impl Into<Cow<'a, str>>) -> Self
    {
        self.about = Some(about.into()).filter(|about| return !about.trim().is_empty());
        return self;
    }

    pub(crate) fn refused(mut self, why_not: impl Into<Cow<'a, str>>) -> Self
    {
        self.refused = Some(why_not.into()).filter(|why_not| return !why_not.trim().is_empty());
        return self;
    }

    pub(crate) fn named(mut self, name: impl Into<Cow<'a, str>>) -> Self
    {
        self.name = name.into();
        return self;
    }

    /// The keys that do the same, where the hint cannot know them.
    pub(crate) fn keyed(mut self, keys: impl Into<Cow<'a, str>>) -> Self
    {
        self.keys = keys.into();
        return self;
    }

    fn show(&self, ui: &mut egui::Ui)
    {
        let widest = (ui.ctx().screen_rect().width() - FREE_BESIDE).max(FREE_BESIDE);
        ui.set_max_width(CARD_WIDTH.min(widest));
        // A card with words that can be marked would stay open while the pointer goes over it.
        ui.style_mut().interaction.selectable_labels = false;
        if !self.explains()
        {
            ui.label(self.name.as_ref());
            return;
        }
        ui.spacing_mut().item_spacing.y = 6.0;
        self.head(ui);
        let hint = self.hint.filter(|_| return !are_names_only(ui.ctx()));
        if let Some(hint) = hint
        {
            ui.add(egui::Label::new(egui::RichText::new(hint.what).color(colors(ui).text)).wrap());
        }
        if let Some(about) = &self.about
        {
            ui.add(egui::Label::new(theme::muted(ui, about.as_ref())).wrap());
        }
        if hint.is_none() && self.refused.is_none() && self.now.is_none()
        {
            return;
        }
        // As wide as the card, which is known once all of it is there.
        let (line, height) = (ui.painter().add(egui::Shape::Noop), ui.cursor().top() + 1.0);
        ui.add_space(6.0);
        if let Some(refused) = &self.refused
        {
            row(ui, "Not now", |ui| value(ui, refused, warning_ink(ui)));
        }
        if let Some(now) = &self.now
        {
            let ink = theme::ink(ui, colors(ui).accent);
            row(ui, "Now", |ui| value(ui, now, ink));
        }
        if let Some(hint) = hint
        {
            row(ui, "Good for", |ui| value(ui, hint.why, colors(ui).text));
            row(ui, "Use it", |ui| value(ui, hint.when, colors(ui).text));
        }
        let across = ui.min_rect().x_range();
        ui.painter().set(line, egui::Shape::hline(across, height, egui::Stroke::new(1.0_f32, colors(ui).line)));
    }

    /// The name, and at the other end of the line the keys that do the same.
    fn head(&self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            let name = theme::strong(ui, self.name.as_ref(), theme::SUBTITLE_SIZE);
            if self.keys.is_empty()
            {
                ui.add(egui::Label::new(name).wrap());
                return;
            }
            let font = theme::strong_font(ui.style(), theme::TINY_SIZE);
            let keys = ui.painter().layout_no_wrap(self.keys.to_string(), font, colors(ui).muted).size().x + 24.0;
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - keys).max(FREE_BESIDE));
                ui.add(egui::Label::new(name).wrap());
            });
            let (cell, _) = ui.allocate_exact_size(vec2(keys, 20.0), egui::Sense::hover());
            key_cap(ui, cell.right_center(), &self.keys);
        });
    }
}

impl<'a> From<&'a Hint> for Said<'a>
{
    fn from(hint: &'a Hint) -> Self
    {
        return Self { name: hint.name.into(), hint: Some(hint), keys: hint.keys.into(), about: None, now: None, refused: None };
    }
}

impl<'a> From<&'a str> for Said<'a>
{
    fn from(words: &'a str) -> Self
    {
        return Self { name: words.into(), hint: None, keys: "".into(), about: None, now: None, refused: None };
    }
}

impl<'a> From<&'a String> for Said<'a>
{
    fn from(words: &'a String) -> Self
    {
        return Self::from(words.as_str());
    }
}

impl From<String> for Said<'_>
{
    fn from(words: String) -> Self
    {
        return Self { name: words.into(), hint: None, keys: "".into(), about: None, now: None, refused: None };
    }
}

/// The whole name of the thing that a card under the pointer tells of.
pub(super) fn title_of_card(ui: &mut egui::Ui, name: &str)
{
    ui.set_width(FACTS_WIDTH);
    ui.label(theme::strong(ui, name, theme::BODY_SIZE));
}

/// What there is to say about every thing of a kind, below what is known of the one under
/// the pointer. Who wants no more than names in the hints knows it already.
pub(super) fn hint_below(ui: &mut egui::Ui, hint: &Hint)
{
    if are_names_only(ui.ctx())
    {
        return;
    }
    ui.add_space(3.0);
    let line = ui.available_rect_before_wrap();
    ui.painter().hline(line.x_range(), line.top(), egui::Stroke::new(1.0_f32, colors(ui).line));
    ui.add_space(5.0);
    value(ui, hint.what, colors(ui).text);
    row(ui, "Good for", |ui| value(ui, hint.why, colors(ui).text));
    row(ui, "Use it", |ui| value(ui, hint.when, colors(ui).text));
}

/// A thing that says something about itself under the pointer.
pub(crate) trait Explained: Sized
{
    /// Say this, whether the thing can be used at the moment or not.
    fn explained<'a>(self, said: impl Into<Said<'a>>) -> Self;

    /// The same for a title or a figure whose words are on the page already: they are
    /// said again only together with something that explains them.
    fn titled<'a>(self, said: impl Into<Said<'a>>) -> Self;

    /// Show a card of its own kind, where the thing under the pointer is a piece of
    /// data that has more to tell than a hint: an item, a mod, a point of a chart.
    fn explained_by(self, draw: impl FnMut(&mut egui::Ui)) -> Self;
}

impl Explained for egui::Response
{
    fn explained<'a>(self, said: impl Into<Said<'a>>) -> Self
    {
        let said = said.into();
        log::note(&self, said.hint.is_some());
        if !is_innermost(&self)
        {
            return self;
        }
        ask_with_the_pointer(&self);
        return self.on_hover_ui(|ui| said.show(ui)).on_disabled_hover_ui(|ui| said.show(ui));
    }

    fn titled<'a>(self, said: impl Into<Said<'a>>) -> Self
    {
        let said = said.into();
        return if said.explains() { self.explained(said) } else { self };
    }

    fn explained_by(self, mut draw: impl FnMut(&mut egui::Ui)) -> Self
    {
        log::note(&self, true);
        if !is_innermost(&self)
        {
            return self;
        }
        return self.on_hover_ui(&mut draw).on_disabled_hover_ui(&mut draw);
    }
}

/// Of the things under the pointer that lie in each other, the one that speaks.
#[derive(Clone, Copy, Debug, Default)]
struct Innermost
{
    pass: u64,
    /// The smallest of those that were drawn so far, and its size.
    found: Option<(egui::Id, f32)>,
    /// The smallest of the frame before, when all were drawn.
    speaks: Option<egui::Id>,
}

/// Whether the pointer rests on this thing, and on none within it that says something
/// about itself: a badge on a row speaks for itself, and the row beside it.
fn is_innermost(thing: &egui::Response) -> bool
{
    if !thing.hovered() && (thing.enabled() || !thing.contains_pointer())
    {
        return false;
    }
    let context = &thing.ctx;
    let (pass, size) = (context.cumulative_pass_nr(), thing.interact_rect.area());
    let speaks = context.data_mut(|data| {
        let innermost: &mut Innermost = data.get_temp_mut_or_default(egui::Id::new(INNERMOST));
        if innermost.pass != pass
        {
            let is_next = innermost.pass.saturating_add(1) == pass;
            let speaks = innermost.found.filter(|_| return is_next).map(|(id, _)| return id);
            *innermost = Innermost { pass, found: None, speaks };
        }
        if innermost.found.is_none_or(|(_, least)| return size <= least)
        {
            innermost.found = Some((thing.id, size));
        }
        return innermost.speaks;
    });
    if speaks == Some(thing.id)
    {
        return true;
    }
    // Which one it is shows in the next frame, and none may come once the pointer rests.
    let (delay, rested) = (context.style().interaction.tooltip_delay, context.input(|input| return input.pointer.time_since_last_movement()));
    if speaks.is_none() || rested <= delay
    {
        context.request_repaint_after_secs((delay - rested).max(0.0));
    }
    return false;
}

/// Over a word or a figure, which nothing else marks as something to rest on, the
/// pointer shows that there is something to read.
fn ask_with_the_pointer(thing: &egui::Response)
{
    if thing.hovered() && !thing.sense.is_focusable()
    {
        thing.ctx.set_cursor_icon(egui::CursorIcon::Help);
    }
}

/// Whether a hint says only what a thing is called and how it stands.
pub(crate) fn are_names_only(context: &egui::Context) -> bool
{
    return context.data(|data| return data.get_temp(egui::Id::new(NAMES_ONLY))).unwrap_or(false);
}

pub(crate) fn say_names_only(context: &egui::Context, is_so: bool)
{
    context.data_mut(|data| data.insert_temp(egui::Id::new(NAMES_ONLY), is_so));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::shown_words::{pointed_words, shown_words};

    const FIT: Hint = Hint {
        name: "Show the whole map",
        what: "Moves the map back until all of it is in view.",
        why: "It is the quickest way out of a place you zoomed into.",
        when: "When you have lost where you are.",
        keys: "F",
    };

    fn card(said: Said<'_>, names_only: bool) -> String
    {
        return shown_words(|context| {
            say_names_only(context, names_only);
            egui::CentralPanel::default().show(context, |ui| said.show(ui));
        });
    }

    #[test]
    fn a_card_tells_what_it_is_what_for_when_and_the_keys()
    {
        let words = card(FIT.now("All of it is in view"), false);
        for part in [FIT.name, FIT.what, FIT.why, FIT.when, "F", "Now", "All of it is in view", "Good for", "Use it"]
        {
            assert!(words.lines().any(|line| return line == part), "{part:?} is missing in {words}");
        }
        assert!(!words.contains("Not now"), "{words}");
    }

    #[test]
    fn what_cannot_be_used_says_why()
    {
        let words = card(FIT.refused("The map is still being read").named("Fit"), false);
        assert!(words.contains("Not now") && words.contains("The map is still being read") && words.starts_with("Fit"), "{words}");
        assert!(!card(FIT.refused(" ").now(""), false).contains("ow\n"), "nothing is said about nothing");
    }

    #[test]
    fn who_knows_the_window_sees_the_name_and_the_state_only()
    {
        assert_eq!(card(Said::from(&FIT), true).lines().collect::<Vec<_>>(), [FIT.name, "F"]);
        assert!(card(FIT.refused("It is read"), true).contains("It is read"));
        assert_eq!(card(Said::from("C:/Games"), true), "C:/Games", "plain words are what they are");
    }

    #[test]
    fn what_lies_in_a_row_speaks_for_itself_and_the_row_beside_it()
    {
        const ROW: Hint = Hint { name: "Row", what: "Opens the mod.", why: "To see more.", when: "When you wonder.", keys: "" };
        let mut draw = |context: &egui::Context| {
            egui::CentralPanel::default().show(context, |ui| {
                let (area, row) = ui.allocate_exact_size(vec2(400.0, 30.0), egui::Sense::click());
                ui.painter().text(area.left_center(), egui::Align2::LEFT_CENTER, "A mod", egui::FontId::default(), egui::Color32::WHITE);
                let mut end = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::right_to_left(egui::Align::Center)));
                end.add(egui::Label::new("badge").selectable(false)).explained(&FIT);
                row.explained(&ROW);
            });
        };
        let (badge, row) = (pointed_words(&mut draw, "badge"), pointed_words(&mut draw, "A mod"));
        assert!(badge.contains(FIT.what) && !badge.contains(ROW.what), "{badge}");
        assert!(row.contains(ROW.what) && !row.contains(FIT.what), "{row}");
    }

    #[test]
    fn what_is_said_of_one_of_many_stands_below_what_it_is()
    {
        let words = card(FIT.about("Three kinds of cars"), false);
        assert!(words.lines().any(|line| return line == "Three kinds of cars"), "{words}");
    }

    #[test]
    fn a_button_that_is_off_explains_itself_too()
    {
        for is_on in [true, false]
        {
            let words = pointed_words(|context| {
                egui::CentralPanel::default().show(context, |ui| {
                    let button = ui.add_enabled(is_on, egui::Button::new("Fit"));
                    button.explained(&FIT);
                });
            }, "Fit");
            assert!(words.contains(FIT.what) && words.contains(FIT.when), "{is_on}: {words}");
        }
    }
}
