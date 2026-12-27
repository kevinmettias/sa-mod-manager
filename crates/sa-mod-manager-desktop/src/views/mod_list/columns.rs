//! Column widths and row sizing, the fixed-width table cell and the list's header row.

use eframe::egui;
use super::super::super::window::ROW_HEIGHT;

pub(in crate::views) const MOD_ROW_DRAG_SPEED: f64 = 0.1;

pub(in crate::views) const MOD_ROW_NAME_RESERVED_WIDTH: f32 = 205.0;

pub(in crate::views) const MOD_ROW_NAME_MIN_WIDTH: f32 = 140.0;

pub(in crate::views) const MOD_THUMBNAIL_W: f32 = 38.0;

pub(in crate::views) const MOD_THUMBNAIL_IMAGE: f32 = 28.0;

pub(in crate::views) const GRIP_W: f32 = 18.0;

pub(in crate::views) const ON_W: f32 = 26.0;

pub(in crate::views) const PRIO_W: f32 = 52.0;

pub(in crate::views) const MOVE_W: f32 = 54.0;

pub(in crate::views) const SUBSYS_W: f32 = 78.0;

pub(in crate::views) const FLAGS_W: f32 = 170.0;

pub(in crate::views) fn profile_table_header(ui: &mut egui::Ui, name_w: f32)
{
    ui.horizontal(|ui| {
        table_cell(ui, GRIP_W, |_ui| {});
        table_cell(ui, ON_W, |ui| {
            ui.strong("On");
        });
        table_cell(ui, PRIO_W, |ui| {
            ui.strong("#").on_hover_text("Load-order priority");
        });
        table_cell(ui, MOVE_W, |_ui| {});
        table_cell(ui, MOD_THUMBNAIL_W, |_ui| {});
        table_cell(ui, name_w, |ui| {
            ui.strong("Mod");
        });
        table_cell(ui, SUBSYS_W, |ui| {
            ui.strong("Subsys").on_hover_text("Content category");
        });
        table_cell(ui, FLAGS_W, |ui| {
            ui.strong("Flags");
        });
        ui.strong("Actions");
    });
}

/// A fixed-width, vertically-centred table cell, so the mod list's columns line
/// up row-to-row instead of drifting with each row's content.
pub(in crate::views) fn table_cell(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui))
{
    let cell_size = egui::vec2(width, ROW_HEIGHT);
    ui.allocate_ui_with_layout(
        cell_size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| add(ui),
    );
}
