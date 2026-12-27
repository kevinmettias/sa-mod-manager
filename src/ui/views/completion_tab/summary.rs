//! The figures of the whole save, over the checklist.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::Checklist;
use super::super::state_marks::{progress_bar, share_of};
use crate::capabilities::progress::ProgressReport;

const SUMMARY_BAR_WIDTH: f32 = 220.0;

/// The bars take less in a narrow window, so that the figures beside them fit.
const SUMMARY_BAR_SHARE: f32 = 0.25;

pub(super) fn summary(ui: &mut egui::Ui, checklist: &Checklist)
{
    let report = &checklist.report;
    let (done, total) = item_totals(report);
    let bar_width = SUMMARY_BAR_WIDTH.min(ui.available_width() * SUMMARY_BAR_SHARE);
    egui::Grid::new("completion_summary").num_columns(3).show(ui, |ui| {
        if let (Some(game), Some(text)) = (&report.game_percent, report.game_percent_text())
        {
            ui.label("The game says").on_hover_text("The percentage the game itself shows for this save");
            let share = game.as_f64().unwrap_or(0.0) / 100.0;
            // cast: allow a share needs no more precision than f32
            progress_bar(ui, bar_width, share as f32);
            ui.strong(format!("{text}%"));
            ui.end_row();
        }
        if let Some(needed) = checklist.data.progress.needed_in_all(report)
        {
            ui.label("What the game counts").on_hover_text(
                "The items the game's own 100% needs. The game gives some of them more weight than others, so its own figure can differ.",
            );
            progress_bar(ui, bar_width, share_of(needed.done, needed.total));
            ui.horizontal(|ui| {
                ui.strong(format!("{:.2}%", needed.percent()));
                quiet_text(ui, format!("{} of {} items", needed.done, needed.total));
            });
            ui.end_row();
        }
        ui.label("The whole checklist").on_hover_text("Every item listed below, whether or not the game counts it");
        progress_bar(ui, bar_width, share_of(done, total));
        ui.horizontal(|ui| {
            ui.strong(format!("{:.2}%", report.true_percent_by_item));
            let by_category = report.true_percent_by_category;
            quiet_text(ui, format!("{done} of {total} items; {by_category:.2}% as the average of the categories"));
        });
        ui.end_row();
    });
    if let Some(package) = &report.package
    {
        ui.weak(format!("Checklist from the package {} {}", package.id, package.version))
            .on_hover_text(&package.content_identity);
    }
}

/// Text that is cut off at the window's edge and shown whole under the
/// pointer. One that is not would widen everything in the tab.
fn quiet_text(ui: &mut egui::Ui, text: String)
{
    ui.add(egui::Label::new(egui::RichText::new(text).weak()).truncate());
}

fn item_totals(report: &ProgressReport) -> (usize, usize)
{
    let mut done = 0usize;
    let mut total = 0usize;
    for category in &report.categories
    {
        done = done.saturating_add(category.done);
        total = total.saturating_add(category.total);
    }
    return (done, total);
}
