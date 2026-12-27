//! The figures of the whole save, beside the checklist.

use eframe::egui;
use super::super::cards::card;
use super::super::progress_marks::{figure_ring, progress_bar, share_of};
use super::super::super::theme::{self, colors};
use super::super::super::window::Checklist;
use crate::capabilities::progress::ProgressReport;

const RING_SIDE: f32 = 132.0;

/// One figure with its bar.
struct Figure<'a>
{
    name: &'a str,
    hint: &'a str,
    value: String,
    /// What the value is made of; empty when it is only a value.
    below: String,
    share: f32,
}

pub(super) fn summary(ui: &mut egui::Ui, checklist: &Checklist)
{
    let report = &checklist.report;
    let (done, total) = item_totals(report);
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let ring = figure_ring(ui, RING_SIDE, share_of(done, total), &format!("{:.1}%", report.true_percent_by_item), "complete");
            ring.on_hover_ui(|ui| {
                ui.label("Every item of the checklist, whether or not the game counts it");
                ui.label(theme::muted(ui, format!("{:.2}% of the items", report.true_percent_by_item)));
                ui.label(theme::muted(ui, format!("{:.2}% as the average of the categories", report.true_percent_by_category)));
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
            });
        });
        for figure in figures(checklist)
        {
            ui.add_space(6.0);
            figure_line(ui, &figure);
        }
        if let Some(package) = &report.package
        {
            ui.add_space(4.0);
            let text = egui::RichText::new(format!("Checklist of {} {}", package.id, package.version)).size(theme::TINY_SIZE);
            ui.add(egui::Label::new(text.color(colors(ui).faint)).truncate()).on_hover_text(&package.content_identity);
        }
    });
}

/// What the game says by itself, and what it needs for its own 100%.
fn figures(checklist: &Checklist) -> Vec<Figure<'static>>
{
    let report = &checklist.report;
    let mut figures = Vec::new();
    if let (Some(game), Some(text)) = (&report.game_percent, report.game_percent_text())
    {
        let share = game.as_f64().unwrap_or(0.0) / 100.0;
        figures.push(Figure {
            name: "The game says",
            hint: "The percentage the game itself shows for this save",
            value: format!("{text}%"),
            below: String::new(),
            // cast: allow a share needs no more precision than f32
            share: share as f32,
        });
    }
    if let Some(needed) = checklist.data.progress.needed_in_all(report)
    {
        figures.push(Figure {
            name: "What the game counts",
            hint: "The items the game's own 100% needs. The game gives some of them more weight than others, so its own figure can differ.",
            value: format!("{:.1}%", needed.percent()),
            below: format!("{} of {}", needed.done, needed.total),
            share: share_of(needed.done, needed.total),
        });
    }
    return figures;
}

fn figure_line(ui: &mut egui::Ui, figure: &Figure<'_>)
{
    let line = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(figure.name).color(colors(ui).muted));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::strong(ui, figure.value.as_str(), theme::BODY_SIZE));
                ui.label(theme::muted(ui, figure.below.as_str()));
            });
        });
        let width = ui.available_width();
        progress_bar(ui, width, figure.share);
    });
    line.response.on_hover_text(figure.hint);
}

fn item_totals(report: &ProgressReport) -> (usize, usize)
{
    return report.categories.iter().fold((0, 0), |(done, total): (usize, usize), category| {
        return (done.saturating_add(category.done), total.saturating_add(category.total));
    });
}
