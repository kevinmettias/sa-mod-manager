//! The Files tab of the mod info window: the library folder and a capped list of the mod's files.

use eframe::egui;
use super::super::page_parts::{fact_line, told};
use super::super::super::window::ManagerWindow;

pub(in crate::views) const MAX_LOG_PREVIEW_BYTES: usize = 5000;

impl ManagerWindow
{

    pub(in crate::views) fn mod_details_files_tab(&mut self, ui: &mut egui::Ui)
    {
        let Some(details) = &self.mod_info else {
            return;
        };
        match &details.source_root
        {
            Some(root) => {
                fact_line(ui, "In the library", &root.display().to_string());
            }
            None => {
                told(ui, "Its files are not in the library, so they cannot be listed.");
            }
        }
        fact_line(ui, "Files", &details.files.len().to_string());
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for file in details.files.iter().take(MAX_LOG_PREVIEW_BYTES)
                {
                    ui.monospace(file);
                }
                let hidden = details.files.len().saturating_sub(MAX_LOG_PREVIEW_BYTES);
                if hidden > 0
                {
                    ui.weak(format!("{hidden} more not shown"));
                }
            });
    }
}
