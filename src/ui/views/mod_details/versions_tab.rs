//! The Versions tab of the mod info window: captured rollback versions, newest first.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::human_bytes;

impl SanAndreasModUi
{

    /// Captured rollback versions of this mod's library source, newest first.
    /// Restoring captures the current version first, so each rollback is itself
    /// reversible.
    pub(in crate::ui::views) fn mod_details_versions_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(details) = self.mod_info.as_ref() else {
            return;
        };
        let Some(versions) = details.versions.as_ref() else {
            ui.label("Loading captured versions...");
            return;
        };
        if versions.is_empty()
        {
            ui.label(
                "No captured versions yet. One is captured before an update replaces the \
                 imported source, so old releases can be restored here.",
            );
            return;
        }
        ui.label(format!(
            "{} captured version(s); restoring captures the current version first.",
            versions.len()
        ));
        let mut restore: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for entry in versions.iter().rev()
                {
                    ui.horizontal(|ui| {
                        ui.monospace(entry.key.as_str());
                        ui.label(entry.release_version.as_deref().unwrap_or("(version unknown)"));
                        ui.weak(format!("{} files, {}", entry.files, human_bytes(entry.bytes)));
                        ui.weak(entry.reason.as_str());
                        if self.is_busy()
                        {
                            ui.add_enabled(false, egui::Button::new("Restore"));
                        }
                        else if ui
                            .button("Restore")
                            .on_hover_text("Capture the current version, then restore this one")
                            .clicked()
                        {
                            restore = Some(entry.key.clone());
                        }
                    });
                }
            });
        if let Some(key) = restore
        {
            self.request_rollback_mod(id, &key);
        }
    }
}
