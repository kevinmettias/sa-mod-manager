//! The flat Category / Target / Winner / Overwrites file table, capped at a row limit.

use eframe::egui;
use super::{ContentEntry, TableLook, viewer_table};
use crate::model::ViewerColumn;
use crate::planning::ViewerRow;

pub(in crate::views) const ROW_CAP: usize = 3000;

/// The flat "Category / Target / Winner / Overwrites" table of the All view.
pub(in crate::views) fn content_table(ui: &mut egui::Ui, rows: &[&ContentEntry], look: TableLook<'_>)
{
    let rows: Vec<ViewerRow<'_>> = rows.iter().map(|entry| return ViewerRow::alone(entry)).collect();
    viewer_table(ui, &ViewerColumn::defaults(), &rows, look);
}
