//! The hint over the window while files are held above it, and what is done with dropped packages or a game folder.

use eframe::egui;
use super::super::state::UiTab;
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
        // The Import page shows the place itself.
        if hovering && (is_busy || self.tab != UiTab::Import)
        {
            egui::Area::new(egui::Id::new("drop_hint"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.heading(if is_busy { FIRST_THE_QUESTION } else { self.drop_hint() });
                    });
                });
        }
        let dropped: Vec<_> = ctx.input(|input| return input.raw.dropped_files.iter().filter_map(|file| return file.path.clone()).collect());
        if dropped.is_empty()
        {
            return;
        }
        if is_busy
        {
            self.status = FIRST_THE_QUESTION.to_string();
            return;
        }
        if self.tab == UiTab::Bytes
            && let Some(file) = dropped.iter().find(|path| return path.is_file())
        {
            self.show_bytes_of(file);
            return;
        }
        self.handle_dropped_paths(dropped);
    }

    fn drop_hint(&self) -> &'static str
    {
        return if self.tab == UiTab::Bytes { "Drop a file to see its bytes" } else { "Drop mods here, or the folder of a game" };
    }
}
