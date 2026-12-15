//! The flat Category / Target / Winner / Overwrites file table, capped at a row limit.

use eframe::egui;
use super::{ContentEntry, CONTENT_GRID_COLUMNS};

pub(in crate::ui::views) const CONTENT_GRID_MIN_COL_WIDTH: f32 = 90.0;

pub(in crate::ui::views) const ROW_CAP: usize = 3000;

/// The flat "Category / Target / Winner / Overwrites" table, shared by the All
/// view and each grouped section. `id` must be unique per instance so nested
/// grids in grouped sections do not collide.
pub(in crate::ui::views) fn content_table(
    ui: &mut egui::Ui,
    id: &str,
    rows: &[&ContentEntry],
    conflict_color: egui::Color32,
)
{
    egui::Grid::new(id.to_string())
        .striped(true)
        .num_columns(CONTENT_GRID_COLUMNS)
        .min_col_width(CONTENT_GRID_MIN_COL_WIDTH)
        .show(ui, |ui| {
            ui.strong("Category");
            ui.strong("Target file");
            ui.strong("Winner");
            ui.strong("Overwrites");
            ui.end_row();
            for entry in rows.iter().take(ROW_CAP)
            {
                ui.label(entry.category.label());
                ui.monospace(&entry.target);
                if entry.is_conflict()
                {
                    ui.colored_label(conflict_color, entry.winner())
                        .on_hover_text(
                            "Load-order winner; a per-file winner override can change what a run copies",
                        );
                }
                else
                {
                    ui.label(entry.winner());
                }
                let overwritten = entry.providers.split_last().map_or_default(|(_, earlier)| earlier);
                if overwritten.is_empty()
                {
                    ui.weak("—");
                }
                else
                {
                    ui.label(overwritten.join(", ")).on_hover_text(
                        "These mods' copies of this file are overwritten by the winner",
                    );
                }
                ui.end_row();
            }
        });
    let hidden = rows.len().saturating_sub(ROW_CAP);
    if hidden > 0
    {
        ui.weak(format!("{hidden} more files not shown"));
    }
}
