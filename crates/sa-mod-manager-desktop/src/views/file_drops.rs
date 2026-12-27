//! The drop hint over the window and the handling of a dropped mod package or game folder.

use eframe::egui;
use super::super::window::ManagerWindow;

const FIRST_THE_QUESTION: &str = "Finish what is open first, then drop it again";

impl ManagerWindow
{
    /// Show a hint while files hover and consume any dropped onto the window. A
    /// dropped folder opens another game, so it waits for an open question and
    /// for the edits of a save, which are about the game that is open.
    pub(crate) fn handle_file_drops(&mut self, ctx: &egui::Context)
    {
        let is_busy = self.is_asking() || self.save_editor.open;
        let hovering = ctx.input(|input| !input.raw.hovered_files.is_empty());
        if hovering
        {
            egui::Area::new(egui::Id::new("drop_hint"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.heading(if is_busy { FIRST_THE_QUESTION } else { "Drop a mod package or game folder" });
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
        match dropped
        {
            Some(_) if is_busy => self.status = FIRST_THE_QUESTION.to_string(),
            Some(path) => self.handle_dropped_path(path),
            None =>
            {}
        }
    }
}
