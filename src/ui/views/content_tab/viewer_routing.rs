//! Routing a content category to its tailored viewer.

use eframe::egui;
use super::{ModLoaderPriorities, ModLoaderLogSummary, CleoDiagnostics, ContentCategory, ContentEntry, content_cleo_view, content_asi_view, content_modloader_view, ModLoaderViewContext, content_grouped};

/// Route a category to its tailored viewer. CLEO, ASI, and ModLoader get bespoke
/// layouts (scripts+companions; plugins vs loaders; folders by ModLoader
/// priority); everything else groups into collapsing sections by winning mod.
#[derive(Clone, Copy)]
pub(in crate::ui::views) struct ContentViewContext<'a>
{
    pub(in crate::ui::views) conflict_color: egui::Color32,
    pub(in crate::ui::views) priorities: Option<&'a ModLoaderPriorities>,
    pub(in crate::ui::views) modloader_log: Option<&'a ModLoaderLogSummary>,
    pub(in crate::ui::views) cleo_diagnostics: Option<&'a CleoDiagnostics>,
}

pub(in crate::ui::views) fn content_group_view(
    ui: &mut egui::Ui,
    category: &ContentCategory,
    rows: &[&ContentEntry],
    context: ContentViewContext<'_>,
)
{
    match category.viewer()
    {
        crate::model::ContentViewerKind::ScriptCompanions => {
            content_cleo_view(ui, rows, context.conflict_color, context.cleo_diagnostics)
        }
        crate::model::ContentViewerKind::PluginLoaders =>
        {
            content_asi_view(ui, rows, context.conflict_color)
        }
        crate::model::ContentViewerKind::LoaderFolders => content_modloader_view(
            ui,
            rows,
            ModLoaderViewContext {
                conflict_color: context.conflict_color,
                priorities: context.priorities,
                modloader_log: context.modloader_log,
            },
        ),
        crate::model::ContentViewerKind::Grouped =>
        {
            content_grouped(ui, category.clone(), rows, context.conflict_color)
        }
    }
}
