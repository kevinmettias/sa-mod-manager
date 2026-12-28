//! What is said about a thing under the pointer: what it is and does, why that
//! helps, and when it is wanted. Every page explains itself with this one card, so
//! that a reader finds the same answer in the same place everywhere. The words are
//! in [`super::hints`], page by page.

use eframe::egui::{self, vec2};
use std::borrow::Cow;
use super::fact_table::{row, value, warning_ink};
use super::finder::key_cap;
use super::super::theme::{self, colors};

pub(crate) mod log;

/// The card is no wider than this, which makes lines of a length that is read easily.
const CARD_WIDTH: f32 = 380.0;
/// Free at both sides of it in a window that is hardly wider.
const FREE_BESIDE: f32 = 24.0;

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
}

/// A hint with what holds at the moment, or plain words where there is nothing to
/// explain, such as the whole of a path that is cut off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said<'a>
{
    name: Cow<'a, str>,
    hint: Option<&'a Hint>,
    keys: Cow<'a, str>,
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
        return self.hint.is_some() || self.now.is_some() || self.refused.is_some();
    }

    /// Nothing is said where this is empty, so that a caller needs no case for it.
    pub(crate) fn now(mut self, now: impl Into<Cow<'a, str>>) -> Self
    {
        self.now = Some(now.into()).filter(|now| return !now.trim().is_empty());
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
        if hint.is_none() && self.refused.is_none() && self.now.is_none()
        {
            return;
        }
        let line = ui.available_rect_before_wrap();
        ui.add_space(3.0);
        ui.painter().hline(line.x_range(), line.top() + 1.0, egui::Stroke::new(1.0_f32, colors(ui).line));
        ui.add_space(3.0);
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
        return Self { name: hint.name.into(), hint: Some(hint), keys: hint.keys.into(), now: None, refused: None };
    }
}

impl<'a> From<&'a str> for Said<'a>
{
    fn from(words: &'a str) -> Self
    {
        return Self { name: words.into(), hint: None, keys: "".into(), now: None, refused: None };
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
        return Self { name: words.into(), hint: None, keys: "".into(), now: None, refused: None };
    }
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
        return self.on_hover_ui(&mut draw).on_disabled_hover_ui(&mut draw);
    }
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
