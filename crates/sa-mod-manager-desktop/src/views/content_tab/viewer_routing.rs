//! What the Content tab shows for one category: the panels its declared
//! capabilities bring, then the viewer its package describes.

use eframe::egui;
use std::collections::BTreeMap;
use super::{
    ScriptDiagnostics, ContentCategories, ContentCategory, ContentEntry,
    FolderLoaderPriorities, TableLook, ViewerStyle, declared_viewer, script_health_panel,
};
use crate::model::RuntimeCapability;

#[derive(Clone, Copy)]
pub(in crate::views) struct ContentViewContext<'a>
{
    pub(in crate::views) conflict_color: egui::Color32,
    /// The names of the mods by their ids.
    pub(in crate::views) names: &'a BTreeMap<String, String>,
    pub(in crate::views) priorities: Option<&'a FolderLoaderPriorities>,
    pub(in crate::views) script_diagnostics: Option<&'a ScriptDiagnostics>,
    /// The categories of the game whose files are shown, and its loader.
    pub(in crate::views) categories: &'a ContentCategories,
}

pub(in crate::views) fn content_group_view(
    ui: &mut egui::Ui,
    category: &ContentCategory,
    rows: &[&ContentEntry],
    context: ContentViewContext<'_>,
)
{
    runtime_panels(ui, category, context);
    let style = ViewerStyle {
        key: &category.short_label(),
        look: TableLook { conflict_color: context.conflict_color, names: context.names },
        priorities: context.priorities,
        loader_folders: context.categories.loader_folders(),
    };
    declared_viewer(ui, &category.viewer(), rows, style);
}

/// What the runtime of these files tells about them, above their list.
pub(in crate::views) fn runtime_panels(ui: &mut egui::Ui, category: &ContentCategory, context: ContentViewContext<'_>)
{
    for capability in category.capabilities()
    {
        match capability
        {
            // These have a page of their own, with the numbers and what they decide.
            RuntimeCapability::FolderPriorities => {}
            RuntimeCapability::ScriptInventory =>
            {
                if let Some(diagnostics) = context.script_diagnostics
                {
                    script_health_panel(ui, diagnostics, &category.label(), context.conflict_color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
