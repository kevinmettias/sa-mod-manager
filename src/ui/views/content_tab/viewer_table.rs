//! The table every viewer lists files in: the columns its section asks for,
//! capped at a row limit.

use super::{CONTENT_GRID_MIN_COL_WIDTH, ROW_CAP};
use crate::model::{ViewerColumn, ViewerColumnKind};
use crate::planning::ViewerRow;
use eframe::egui;

const NOTHING: &str = "—";

/// Show `rows` under the headings of `columns`. `id` must be unique per
/// instance so nested tables do not collide.
pub(in crate::ui::views) fn viewer_table(
    ui: &mut egui::Ui,
    id: &str,
    columns: &[ViewerColumn],
    rows: &[ViewerRow<'_>],
    conflict_color: egui::Color32,
)
{
    egui::Grid::new(id.to_string())
        .striped(true)
        .num_columns(columns.len())
        .min_col_width(CONTENT_GRID_MIN_COL_WIDTH)
        .show(ui, |ui| {
            for column in columns
            {
                ui.strong(&column.label);
            }
            ui.end_row();
            for row in rows.iter().take(ROW_CAP)
            {
                for column in columns
                {
                    table_cell(ui, column, row, conflict_color);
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

fn table_cell(
    ui: &mut egui::Ui,
    column: &ViewerColumn,
    row: &ViewerRow<'_>,
    conflict_color: egui::Color32,
)
{
    let entry = row.entry;
    match column.kind
    {
        ViewerColumnKind::Category => hinted(ui.label(entry.category.label()), &column.hint),
        ViewerColumnKind::Target => hinted(ui.monospace(&entry.target), &column.hint),
        ViewerColumnKind::Winner if entry.is_conflict() =>
        {
            hinted(ui.colored_label(conflict_color, entry.winner()), &column.hint);
        }
        ViewerColumnKind::Winner =>
        {
            ui.label(entry.winner());
        }
        ViewerColumnKind::Companions =>
        {
            let names: Vec<&str> =
                row.companions.iter().map(|companion| return base_name(&companion.target)).collect();
            let paths: Vec<&str> =
                row.companions.iter().map(|companion| return companion.target.as_str()).collect();
            listed(ui, &names, &paths.join("\n"));
        }
        ViewerColumnKind::Overwrites =>
        {
            let overwritten: Vec<&str> = entry
                .providers
                .split_last()
                .map(|(_, earlier)| return earlier.iter().map(String::as_str).collect())
                .unwrap_or_default();
            listed(ui, &overwritten, &column.hint);
        }
    }
}

/// The names in one cell, or a dash when there are none.
fn listed(ui: &mut egui::Ui, names: &[&str], hint: &str)
{
    if names.is_empty()
    {
        ui.weak(NOTHING);
        return;
    }
    hinted(ui.label(names.join(", ")), hint);
}

fn hinted(response: egui::Response, hint: &str)
{
    if !hint.is_empty()
    {
        response.on_hover_text(hint);
    }
}

/// The last path segment of a forward-slash target (its file name).
fn base_name(target: &str) -> &str
{
    return target.rsplit('/').next().unwrap_or(target);
}
