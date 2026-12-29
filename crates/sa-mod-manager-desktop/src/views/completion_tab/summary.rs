//! The figures of the whole save, beside the checklist.

use eframe::egui;
use super::super::cards::card;
use super::super::compact_text::as_sentence;
use super::super::hint::{Explained, Hint, Said};
use super::super::hints;
use super::super::progress_marks::{figure_ring, progress_bar, share_of};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, SincePanelState};
use super::super::page_parts::thousands;
use super::gain_bar::{gain_bar, most_of_the_rest, parts_of};
use super::group_cards::GroupSign;
use super::item_row::ItemRow;
use super::look_of;
use super::region_table::WantedList;
use super::sections::When;
use super::time_left::time_left_line;
use crate::capabilities::progress::ProgressReport;
use crate::workspace::SessionProgress;

const RING_SIDE: f32 = 132.0;

/// From this width on, the figures stand beside the ring and not below it.
const WIDE_CARD: f32 = 620.0;

/// So many of the steps that add the most are named.
const STEPS_NAMED: usize = 3;

/// One figure with its bar. It has the name that the filter gives it.
struct Figure
{
    hint: &'static Hint,
    /// What the hint adds to the figure.
    now: String,
    /// Items, and no second percentage beside the one in the ring.
    value: String,
    share: f32,
}

/// What the ring says, and the count beside it. Where the game shows a percentage of its own
/// it is that one: it is what the player knows from the game, and what the save is called by.
/// The checklist holds more than the game counts, and has a line of its own then.
pub(in crate::views) struct Headline
{
    pub(in crate::views) figure: String,
    pub(in crate::views) word: &'static str,
    pub(in crate::views) share: f32,
    /// What the ring is of.
    about: &'static Hint,
    /// What the count is of.
    pub(in crate::views) title: &'static Hint,
    pub(in crate::views) done: usize,
    pub(in crate::views) total: usize,
    /// How much of the game's percentage is missing. Not everything adds alike to it, so
    /// this says what the count does not.
    missing: Option<String>,
}

impl Headline
{
    pub(in crate::views) fn of(checklist: &Checklist) -> Self
    {
        let report = &checklist.report;
        let (done, total) = item_totals(report);
        let game = report.game_percent.as_ref().and_then(|percent| return percent.as_f64()).zip(report.game_percent_text());
        let Some((percent, figure)) = game else
        {
            let figure = format!("{:.1}%", report.true_percent_by_item);
            let title = &hints::story::WHOLE_CHECKLIST;
            return Self { figure, word: "complete", share: share_of(done, total), about: &hints::story::ITEMS_PERCENT, title, done, total, missing: None };
        };
        let whole = (&hints::story::WHOLE_CHECKLIST, done, total);
        let needed = checklist.data.progress.needed_in_all(report);
        let decimals = figure.split_once('.').map_or(0, |(_, decimals)| return decimals.len());
        let missing = needed.as_ref().map(|_| return format!("{:.*}%", decimals, (100.0 - percent).max(0.0)));
        let (title, done, total) = needed.map_or(whole, |needed| return (&hints::story::COUNTED_BY_GAME, needed.done, needed.total));
        // cast: allow a share needs no more precision than f32
        let share = (percent / 100.0) as f32;
        return Self { figure: format!("{figure}%"), word: "of the game", share, about: &hints::story::GAME_PERCENT, title, done, total, missing };
    }

    /// The ring with its figure, and in its hint what that is worked out from.
    pub(in crate::views) fn ring(&self, ui: &mut egui::Ui, side: f32, report: &ProgressReport) -> egui::Response
    {
        let ring = figure_ring(ui, side, self.share, &self.figure, self.word);
        return ring.explained(self.about.now(figures_of(report)));
    }

    /// The count and what it is of.
    pub(in crate::views) fn count(&self) -> Said<'static>
    {
        return self.title.now(count_in_words(self.done, self.total));
    }
}

/// `147 of 437 are done, 290 are left.`
fn count_in_words(done: usize, total: usize) -> String
{
    return format!("{} of {} are done, {} are left.", thousands(done), thousands(total), thousands(total.saturating_sub(done)));
}

/// The percentages beside the one in the ring.
fn figures_of(report: &ProgressReport) -> String
{
    let of_items = format!("{:.2}% of all items of the checklist are done", report.true_percent_by_item);
    let by_category = format!("{:.2}% as the average of its categories", report.true_percent_by_category);
    return format!("{of_items}, {by_category}");
}

/// The figures, and what a click on a step asks to be listed.
pub(super) fn summary(ui: &mut egui::Ui, checklist: &Checklist, sessions: &[SessionProgress], since: &SincePanelState) -> Option<WantedList>
{
    let headline = Headline::of(checklist);
    return card(ui, |ui| {
        let mut wanted = None;
        let is_wide = ui.available_width() >= WIDE_CARD;
        ui.horizontal(|ui| {
            headline.ring(ui, RING_SIDE, &checklist.report);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(theme::muted(ui, headline.title.name)).explained(headline.count());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(theme::strong(ui, thousands(headline.done), theme::DISPLAY_SIZE)).explained(headline.count());
                    ui.label(egui::RichText::new(format!("of {}", thousands(headline.total))).color(colors(ui).muted)).explained(headline.count());
                });
                let left = headline.total.saturating_sub(headline.done);
                let words = match (left, &headline.missing)
                {
                    (0, _) => "Everything is done".to_string(),
                    (_, Some(missing)) => format!("{} left, worth {missing}", thousands(left)),
                    (_, None) => format!("{} left to do", thousands(left)),
                };
                ui.label(theme::muted(ui, words)).explained(headline.count());
                super::since::gained_line(ui, since);
            });
            if is_wide
            {
                ui.add_space(28.0);
                ui.vertical(|ui| wanted = figure_lines(ui, checklist, &headline, sessions));
            }
        });
        if !is_wide
        {
            wanted = figure_lines(ui, checklist, &headline, sessions);
        }
        return best_steps(ui, checklist).or(wanted);
    });
}

/// The categories whose next item adds the most to the game's own percentage.
/// A click lists one of them.
fn best_steps(ui: &mut egui::Ui, checklist: &Checklist) -> Option<WantedList>
{
    let steps = checklist.data.progress.best_gains(&checklist.report, STEPS_NAMED);
    if steps.is_empty()
    {
        return None;
    }
    ui.add_space(4.0);
    ui.label(theme::muted(ui, hints::story::BEST_STEPS.name)).explained(&hints::story::BEST_STEPS);
    // Lines that belong together.
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut wanted = None;
    for (category, gain) in steps
    {
        let Some(words) = gain.next_in_words() else
        {
            continue;
        };
        let index = checklist.data.progress.categories.iter().position(|known| return known.id == category.id);
        let row = ItemRow {
            sign: index.map(|index| return GroupSign::Category(look_of(checklist, index, &category.id), When::Now)),
            name: &category.name,
            person: None,
            below: Vec::new(),
            end: words,
            end_color: colors(ui).muted,
            is_open: None,
        };
        let about = hints::story::BEST_STEP.named(category.name.as_str()).now(as_sentence(&gain.in_words()));
        if row.show(ui).explained(about).clicked()
        {
            wanted = Some(WantedList { region: None, category: Some(category.id.clone()) });
        }
    }
    return wanted;
}

/// Which categories the game's own percentage comes from, for a save that has one and a
/// package that knows it. A click on a part of the bar gives its category.
pub(super) fn game_percentage(ui: &mut egui::Ui, checklist: &Checklist) -> Option<String>
{
    let parts = parts_of(checklist).filter(|_| return checklist.report.game_percent.is_some())?;
    return ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(theme::muted(ui, hints::story::GAIN_SOURCES.name)).explained(&hints::story::GAIN_SOURCES);
        return gain_bar(ui, &parts);
    }).inner;
}

/// Below that bar, where there is room for it: the categories with most of what is missing.
fn rest_of_percentage(ui: &mut egui::Ui, checklist: &Checklist)
{
    let parts = parts_of(checklist).filter(|_| return checklist.report.game_percent.is_some());
    if let Some(words) = parts.and_then(|parts| return most_of_the_rest(&parts))
    {
        ui.label(theme::muted(ui, words)).explained(&hints::story::GAIN_REST);
    }
}

/// The count that the headline does not tell, where there are two.
fn other_count(checklist: &Checklist, headline: &Headline) -> Option<Figure>
{
    let needed = checklist.data.progress.needed_in_all(&checklist.report)?;
    if headline.title == &hints::story::COUNTED_BY_GAME
    {
        let (done, total) = item_totals(&checklist.report);
        let hint = &hints::story::WHOLE_CHECKLIST;
        return Some(Figure { hint, now: count_in_words(done, total), value: format!("{} of {}", thousands(done), thousands(total)), share: share_of(done, total) });
    }
    return Some(Figure {
        hint: &hints::story::COUNTED_BY_GAME,
        now: format!("{:.1}% of them are done. {}", needed.percent(), count_in_words(needed.done, needed.total)),
        value: format!("{} of {}", thousands(needed.done), thousands(needed.total)),
        share: share_of(needed.done, needed.total),
    });
}

fn figure_lines(ui: &mut egui::Ui, checklist: &Checklist, headline: &Headline, sessions: &[SessionProgress]) -> Option<WantedList>
{
    ui.add_space(6.0);
    let category = game_percentage(ui, checklist);
    rest_of_percentage(ui, checklist);
    if checklist.report.game_percent.is_some()
    {
        time_left_line(ui, &checklist.report, sessions);
    }
    if let Some(figure) = other_count(checklist, headline)
    {
        ui.add_space(6.0);
        figure_line(ui, &figure);
    }
    return category.map(|category| return WantedList { region: None, category: Some(category) });
}

/// A figure with its bar.
fn figure_line(ui: &mut egui::Ui, figure: &Figure)
{
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let words = ui.horizontal(|ui| {
            let name = ui.label(egui::RichText::new(figure.hint.name).color(colors(ui).muted));
            let value = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                return ui.label(theme::strong(ui, figure.value.as_str(), theme::BODY_SIZE));
            });
            return name | value.inner;
        });
        let width = ui.available_width();
        let bar = progress_bar(ui, width, figure.share);
        (words.response | words.inner | bar).explained(figure.hint.now(figure.now.as_str()));
    });
}

pub(in crate::views) fn item_totals(report: &ProgressReport) -> (usize, usize)
{
    return report.categories.iter().fold((0, 0), |(done, total): (usize, usize), category| {
        return (done.saturating_add(category.done), total.saturating_add(category.total));
    });
}
