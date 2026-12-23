//! The generic viewer: one collapsing section per group, each with its own file table.

use eframe::egui;
use super::{ContentCategory, ContentEntry, group_entries, content_table};

pub(in crate::ui::views) const DEFAULT_OPEN_GROUP_LIMIT: usize = 8;

/// One collapsing section per group (ModLoader mod folder, or winning mod for
/// other categories), each carrying its own file table and a conflict count.
pub(in crate::ui::views) fn content_grouped(
    ui: &mut egui::Ui,
    category: ContentCategory,
    rows: &[&ContentEntry],
    conflict_color: egui::Color32,
)
{
    let groups = group_entries(category.clone(), rows);
    // Open every section when there are only a handful, so small profiles read at
    // a glance; collapse by default once the list would get long.
    let default_open = groups.len() <= DEFAULT_OPEN_GROUP_LIMIT;
    for (label, group_rows) in groups
    {
        let conflicts = group_rows
            .iter()
            .filter(|entry| entry.is_conflict())
            .count();
        let header = if conflicts > 0
        {
            format!(
                "{label} — {} files, {conflicts} conflicts",
                group_rows.len()
            )
        }
        else
        {
            format!("{label} — {} files", group_rows.len())
        };
        egui::CollapsingHeader::new(header)
            .id_salt(format!("content_group_{}_{label}", category.short_label()))
            .default_open(default_open)
            .show(ui, |ui| {
                content_table(
                    ui,
                    &format!("content_grid_{}_{label}", category.short_label()),
                    &group_rows,
                    conflict_color,
                );
            });
    }
}
