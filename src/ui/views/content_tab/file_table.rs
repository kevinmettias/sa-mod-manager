//! The flat Category / Target / Winner / Overwrites file table, capped at a row limit.

use eframe::egui;
use super::{ContentEntry, viewer_table};
use crate::model::ViewerColumn;
use crate::planning::ViewerRow;

pub(in crate::ui::views) const CONTENT_GRID_MIN_COL_WIDTH: f32 = 90.0;

pub(in crate::ui::views) const ROW_CAP: usize = 3000;

/// The flat "Category / Target / Winner / Overwrites" table of the All view.
/// `id` must be unique per instance.
pub(in crate::ui::views) fn content_table(
    ui: &mut egui::Ui,
    id: &str,
    rows: &[&ContentEntry],
    conflict_color: egui::Color32,
)
{
    let rows: Vec<ViewerRow<'_>> = rows.iter().map(|entry| return ViewerRow::alone(entry)).collect();
    viewer_table(ui, id, &ViewerColumn::defaults(), &rows, conflict_color);
}
