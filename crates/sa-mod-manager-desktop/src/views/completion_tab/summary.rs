//! The figures of the whole save, beside the checklist.

use eframe::egui;
use super::super::cards::card;
use super::super::progress_marks::{figure_ring, progress_bar, share_of};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, SincePanelState};
use super::gain_bar::{gain_bar, parts_of};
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

/// One figure with its bar. It has the name that the chart, the filter and the
/// Overview give it.
struct Figure
{
    name: &'static str,
    hint: String,
    value: String,
    share: f32,
    /// It is the game's own: its bar can tell the categories apart, and a pace is known for it.
    is_of_game: bool,
}

/// The figures, and what a click on a step asks to be listed.
pub(super) fn summary(ui: &mut egui::Ui, checklist: &Checklist, sessions: &[SessionProgress], since: &SincePanelState) -> Option<WantedList>
{
    let report = &checklist.report;
    let (done, total) = item_totals(report);
    return card(ui, |ui| {
        let mut wanted = None;
        let is_wide = ui.available_width() >= WIDE_CARD;
        ui.horizontal(|ui| {
            let ring = figure_ring(ui, RING_SIDE, share_of(done, total), &format!("{:.1}%", report.true_percent_by_item), "complete");
            ring.on_hover_ui(|ui| {
                ui.label("Every item of the checklist, whether or not the game counts it");
                ui.label(theme::muted(ui, format!("{:.2}% of the items", report.true_percent_by_item)));
                ui.label(theme::muted(ui, format!("{:.2}% as the average of the categories", report.true_percent_by_category)));
                if let Some(package) = &report.package
                {
                    ui.label(theme::muted(ui, format!("Checklist of {} {}", package.id, package.version)));
                }
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(theme::muted(ui, "The whole checklist"));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(theme::strong(ui, done.to_string(), theme::DISPLAY_SIZE));
                    ui.label(egui::RichText::new(format!("of {total}")).color(colors(ui).muted));
                });
                let left = total.saturating_sub(done);
                ui.label(theme::muted(ui, if left == 0 { "Everything is done".to_string() } else { format!("{left} left to do") }));
                super::since::gained_line(ui, since);
            });
            if is_wide
            {
                ui.add_space(28.0);
                ui.vertical(|ui| wanted = figure_lines(ui, checklist, sessions));
            }
        });
        if !is_wide
        {
            wanted = figure_lines(ui, checklist, sessions);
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
    ui.label(theme::muted(ui, "Adds the most to the game's percentage now"));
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
        if row.show(ui).on_hover_text("List what is left of it").clicked()
        {
            wanted = Some(WantedList { region: None, category: Some(category.id.clone()) });
        }
    }
    return wanted;
}

/// What the game says by itself.
fn game_figure(checklist: &Checklist) -> Option<Figure>
{
    let report = &checklist.report;
    let share = report.game_percent.as_ref()?.as_f64().unwrap_or(0.0) / 100.0;
    return Some(Figure {
        name: "The game's percentage",
        hint: "What the game itself shows for this save".to_string(),
        value: format!("{}%", report.game_percent_text()?),
        // cast: allow a share needs no more precision than f32
        share: share as f32,
        is_of_game: true,
    });
}

/// The game's own percentage with its bar, for a save that has one. A click on a
/// part of the bar gives its category.
pub(super) fn game_percentage(ui: &mut egui::Ui, checklist: &Checklist) -> Option<String>
{
    return figure_line(ui, checklist, &game_figure(checklist)?);
}

/// What the game says by itself, and what it needs for its own 100%.
fn figures(checklist: &Checklist) -> Vec<Figure>
{
    let report = &checklist.report;
    let mut figures: Vec<Figure> = game_figure(checklist).into_iter().collect();
    if let Some(needed) = checklist.data.progress.needed_in_all(report)
    {
        figures.push(Figure {
            name: "What the game counts",
            hint: format!(
                "The items the game's own 100% needs: {:.1}% of them are done. The game gives some more weight than others, so its percentage can differ.",
                needed.percent()
            ),
            // Items, and no third percentage beside the ring and the game's own.
            value: format!("{} of {}", needed.done, needed.total),
            share: share_of(needed.done, needed.total),
            is_of_game: false,
        });
    }
    return figures;
}

fn figure_lines(ui: &mut egui::Ui, checklist: &Checklist, sessions: &[SessionProgress]) -> Option<WantedList>
{
    let mut wanted = None;
    for figure in figures(checklist)
    {
        ui.add_space(6.0);
        let category = figure_line(ui, checklist, &figure);
        if figure.is_of_game
        {
            time_left_line(ui, &checklist.report, sessions);
        }
        wanted = category.map(|category| return WantedList { region: None, category: Some(category) }).or(wanted);
    }
    return wanted;
}

/// A figure with its bar, and the category of the part that was clicked in it.
fn figure_line(ui: &mut egui::Ui, checklist: &Checklist, figure: &Figure) -> Option<String>
{
    return ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let words = ui.horizontal(|ui| {
            ui.label(egui::RichText::new(figure.name).color(colors(ui).muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::strong(ui, figure.value.as_str(), theme::BODY_SIZE));
            });
        });
        words.response.on_hover_text(&figure.hint);
        if let Some(parts) = parts_of(checklist).filter(|_| return figure.is_of_game)
        {
            return gain_bar(ui, &parts);
        }
        let width = ui.available_width();
        progress_bar(ui, width, figure.share).on_hover_text(&figure.hint);
        return None;
    }).inner;
}

pub(in crate::views) fn item_totals(report: &ProgressReport) -> (usize, usize)
{
    return report.categories.iter().fold((0, 0), |(done, total): (usize, usize), category| {
        return (done.saturating_add(category.done), total.saturating_add(category.total));
    });
}
