//! What is known about an item, as a table: when it opens, what it needs, where
//! it starts. The map's card, its hints and the checklist show the same one.

use eframe::egui::{self, Color32};
use super::super::theme::{self, colors};
use crate::capabilities::progress::{Availability, FactKind, ItemStanding, WhenRow};

/// The room of the words before the facts.
const LABEL_WIDTH: f32 = 82.0;
/// Between them and the facts.
const LABEL_GAP: f32 = 6.0;

const ROW_GAP: f32 = 5.0;

/// The width a hint with a table has.
pub(super) const HINT_WIDTH: f32 = 330.0;

/// The table of an item. `can_go_to` says whether a name can be clicked, and
/// the name that was clicked is returned.
pub(super) fn fact_table(ui: &mut egui::Ui, standing: &ItemStanding, can_go_to: impl Fn(&str) -> bool) -> Option<String>
{
    let mut clicked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        for row in standing.when_rows()
        {
            clicked = when_row(ui, &row, &can_go_to).or(clicked.take());
        }
        // Advice on what is missed for good helps nobody.
        if matches!(standing.availability, Availability::Missed { .. })
        {
            return;
        }
        for (kind, text) in standing.facts.rows()
        {
            let ink = if kind == FactKind::Risk { warning_ink(ui) } else { colors(ui).text };
            row(ui, kind.label(), |ui| value(ui, &text, ink));
        }
        if let Some(note) = &standing.facts.note
        {
            row(ui, "Details", |ui| value(ui, note, colors(ui).muted));
        }
    });
    return clicked;
}

/// The one line of the table that is told wherever there is room for no other: what
/// to be careful of.
pub(super) fn risk_row(ui: &mut egui::Ui, standing: &ItemStanding)
{
    for (kind, text) in standing.facts.rows().into_iter().filter(|(kind, _)| return *kind == FactKind::Risk)
    {
        let ink = warning_ink(ui);
        row(ui, kind.label(), |ui| value(ui, &text, ink));
    }
}

/// A line of a table: a quiet word, and what it says beside it.
pub(super) fn row(ui: &mut egui::Ui, label: &str, draw: impl FnOnce(&mut egui::Ui))
{
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(egui::vec2(LABEL_WIDTH - LABEL_GAP, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            // A long one goes on below itself, and never up to the value.
            ui.set_width(LABEL_WIDTH - LABEL_GAP);
            let ink = colors(ui).faint;
            ui.label(egui::RichText::new(label).size(theme::SMALL_SIZE).color(ink));
        });
        ui.add_space(LABEL_GAP);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            draw(ui);
        });
    });
}

/// The same for what is taller than a line of text: the label stands at the middle of it.
pub(super) fn row_of_tiles(ui: &mut egui::Ui, label: &str, height: f32, draw: impl FnOnce(&mut egui::Ui))
{
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (cell, _) = ui.allocate_exact_size(egui::vec2(LABEL_WIDTH, height), egui::Sense::hover());
        ui.painter().text(cell.left_center(), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(theme::SMALL_SIZE), colors(ui).faint);
        draw(ui);
    });
}

pub(super) fn value(ui: &mut egui::Ui, text: &str, ink: Color32)
{
    ui.add(egui::Label::new(egui::RichText::new(text).size(theme::SMALL_SIZE + 0.5).color(ink)).wrap());
}

fn when_row(ui: &mut egui::Ui, when: &WhenRow, can_go_to: &impl Fn(&str) -> bool) -> Option<String>
{
    let mut clicked = None;
    row(ui, when.label, |ui| {
        for name in &when.names
        {
            if can_go_to(name)
            {
                let link = egui::Link::new(egui::RichText::new(name).size(theme::SMALL_SIZE + 0.5));
                if ui.add(link).on_hover_text("Show it on the map").clicked()
                {
                    clicked = Some(name.clone());
                }
                continue;
            }
            value(ui, name, colors(ui).text);
        }
        if let Some(more) = &when.more
        {
            value(ui, more, colors(ui).muted);
        }
    });
    return clicked;
}

/// The colour of a warning, dark enough to be read on a light ground.
pub(super) fn warning_ink(ui: &egui::Ui) -> Color32
{
    let warning = colors(ui).warning;
    return if ui.visuals().dark_mode { warning } else { theme::mixed(warning, Color32::BLACK, 0.35) };
}
