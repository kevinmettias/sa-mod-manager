//! The ASI viewer: plugins, then the loader/proxy DLLs that boot them.

use eframe::egui;
use super::{ContentEntry, asi_view, content_table, CARD_VERTICAL_GAP};

/// The ASI viewer: plugins, then the loader/proxy DLLs that boot them, then any
/// other files — so a clashing loader is obvious versus a duplicate plugin.
pub(in crate::ui::views) fn content_asi_view(ui: &mut egui::Ui, rows: &[&ContentEntry], conflict_color: egui::Color32)
{
    let view = asi_view(rows);
    ui.strong(format!("{} ASI plugins", view.plugins.len()));
    if view.plugins.is_empty()
    {
        ui.weak("No .asi plugins in this profile.");
    }
    else
    {
        content_table(ui, "asi_plugins_grid", &view.plugins, conflict_color);
    }
    if !view.loaders.is_empty()
    {
        ui.add_space(CARD_VERTICAL_GAP);
        ui.strong(format!("{} loader / proxy DLLs", view.loaders.len()));
        ui.weak("These hook the game to load ASI plugins (e.g. Ultimate ASI Loader). Normally only one should win.");
        content_table(ui, "asi_loaders_grid", &view.loaders, conflict_color);
    }
    if !view.other.is_empty()
    {
        ui.add_space(CARD_VERTICAL_GAP);
        ui.strong(format!("{} other files", view.other.len()));
        content_table(ui, "asi_other_grid", &view.other, conflict_color);
    }
}
