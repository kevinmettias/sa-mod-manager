//! The line over the checklist and the map that says what is waiting to be
//! written into the save, and writes it.

use eframe::egui;
use super::super::san_andreas_mod_ui::{SanAndreasModUi, SavePlace};
use super::super::state::UiTab;

impl SanAndreasModUi
{
    pub(super) fn save_marks_bar(&mut self, ui: &mut egui::Ui)
    {
        let marks = &self.completion.save_marks;
        let Some(save) = marks.save().filter(|_| return marks.count() > 0) else
        {
            return;
        };
        let count = marks.count();
        let hint = match &save.place
        {
            SavePlace::File(path) => format!("Changes {} after a backup of it", path.display()),
            SavePlace::InSet(save) => format!(
                "Adds a revision to the save set `{}`. The next launch of the profile puts it in the game's folder, and \
                 the save as it is now stays in the set's history",
                save.set
            ),
        };
        let name = save.file_name();
        let note = self.completion.checklist.as_ref().and_then(|checklist| return checklist.data.progress.mark_note.as_ref());
        let (mut write, mut discard) = (false, false);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(if count == 1 { "1 item to mark".to_string() } else { format!("{count} items to mark") });
                write = ui.button(format!("Write to {name}")).on_hover_text(hint).clicked();
                discard = ui.button("Discard").clicked();
                if matches!(self.tab, UiTab::Map)
                {
                    ui.weak("The Completion tab shows them all.");
                }
            });
            if let Some(note) = note
            {
                ui.weak(note);
            }
        });
        if write
        {
            self.write_save_marks();
        }
        else if discard
        {
            self.completion.save_marks.clear();
        }
    }
}
