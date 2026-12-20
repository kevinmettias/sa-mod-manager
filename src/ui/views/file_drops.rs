//! The drop hint over the window and the handling of a dropped mod package or game folder.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;

impl SanAndreasModUi
{
    /// Show a hint while files hover and consume any dropped onto the window.
    pub(in crate::ui) fn handle_file_drops(&mut self, ctx: &egui::Context)
    {
        let hovering = ctx.input(|input| !input.raw.hovered_files.is_empty());
        if hovering
        {
            egui::Area::new(egui::Id::new("drop_hint"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.heading("Drop a mod package or game folder");
                    });
                });
        }
        let dropped = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .find_map(|file| file.path.clone())
        });
        if let Some(path) = dropped
        {
            self.handle_dropped_path(path);
        }
    }
}
