//! What the Content tab shows for one category: the panels its declared
//! capabilities bring, then the viewer its package describes.

use eframe::egui;
use super::{
    ScriptDiagnostics, ContentCategories, ContentCategory, ContentEntry, ModLoaderLogSummary,
    ModLoaderPriorities, ViewerStyle, declared_viewer, loader_folder_panels, script_health_panel,
};
use crate::model::RuntimeCapability;

#[derive(Clone, Copy)]
pub(in crate::ui::views) struct ContentViewContext<'a>
{
    pub(in crate::ui::views) conflict_color: egui::Color32,
    pub(in crate::ui::views) priorities: Option<&'a ModLoaderPriorities>,
    pub(in crate::ui::views) modloader_log: Option<&'a ModLoaderLogSummary>,
    pub(in crate::ui::views) script_diagnostics: Option<&'a ScriptDiagnostics>,
    /// The categories of the game whose files are shown, and its loader.
    pub(in crate::ui::views) categories: &'a ContentCategories,
}

pub(in crate::ui::views) fn content_group_view(
    ui: &mut egui::Ui,
    category: &ContentCategory,
    rows: &[&ContentEntry],
    context: ContentViewContext<'_>,
)
{
    for capability in category.capabilities()
    {
        match capability
        {
            RuntimeCapability::FolderPriorities => loader_folder_panels(ui, rows, context),
            RuntimeCapability::ScriptInventory =>
            {
                if let Some(diagnostics) = context.script_diagnostics
                {
                    script_health_panel(ui, diagnostics, &category.label(), context.conflict_color);
                }
            }
        }
    }
    let style = ViewerStyle {
        key: &category.short_label(),
        conflict_color: context.conflict_color,
        priorities: context.priorities,
        loader_folders: context.categories.loader_folders(),
    };
    declared_viewer(ui, &category.viewer(), rows, style);
}

#[cfg(test)]
mod tests;
