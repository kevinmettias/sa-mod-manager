//! The row above the checklist and the map that says which save they show, and
//! lets the user read another one without typing a path.

use eframe::egui;
use super::super::san_andreas_mod_ui::{SanAndreasModUi, SaveLabel, SavePlace};
use super::human_datetime;
use std::path::PathBuf;

const PICKER_WIDTH: f32 = 300.0;

/// What a narrow window keeps free beside the list, for the button after it.
const BUTTON_ROOM: f32 = 70.0;

/// How many saves of a save set the list offers; the Saves tab has them all.
const LISTED_SET_SAVES: usize = 12;

/// What the user chose in the row, applied after it is drawn.
enum SaveChoice
{
    Newest,
    Save(SavePlace),
    Browse,
    Reload,
}

/// What the row shows about the panel below it.
pub(super) struct PickerStatus<'a>
{
    pub(super) shown: Option<&'a SaveLabel>,
    pub(super) is_loading: bool,
    /// What is being read, for the text beside the spinner.
    pub(super) reading: &'static str,
}

impl SanAndreasModUi
{
    /// The saves of the profile's save set, to choose from beside the ones in
    /// the game's folder.
    fn set_saves(&self) -> Vec<(String, SavePlace)>
    {
        let Some(Ok(Some(history))) = &self.save_panel.set else
        {
            return Vec::new();
        };
        return history
            .revisions
            .iter()
            .flat_map(|revision| return revision.saves.iter().map(move |save| return (revision, save)))
            .take(LISTED_SET_SAVES)
            .map(|(revision, save)| {
                let when = if save.written_unix == 0 { revision.captured_unix } else { save.written_unix };
                let text = format!("{}   {}   in set `{}`", save.save.file_name(), human_datetime(when), history.set);
                return (text, SavePlace::InSet(save.save.clone()));
            })
            .collect();
    }

    pub(super) fn save_picker(&mut self, ui: &mut egui::Ui, status: &PickerStatus<'_>)
    {
        let mut choice = None;
        ui.horizontal(|ui| {
            ui.label("Save");
            let picked = picked_text(self.save_source.picked(), status.shown);
            // A long file name is shortened before it pushes the button out.
            ui.scope(|ui| {
                ui.set_max_width((ui.available_width() - BUTTON_ROOM).max(0.0));
                egui::ComboBox::from_id_salt("save_source")
                    .width(PICKER_WIDTH)
                    .truncate()
                    .selected_text(picked.as_str())
                    .show_ui(ui, |ui| {
                        let follows = self.save_source.picked().is_none();
                        if ui.selectable_label(follows, "Newest save (follows the game)").clicked()
                        {
                            choice = Some(SaveChoice::Newest);
                        }
                        for save in &self.save_panel.files
                        {
                            let path = SavePlace::File(PathBuf::from(&save.path));
                            let selected = self.save_source.picked() == Some(&path);
                            let text = format!("{}   {}", save.name, human_datetime(save.mtime_unix));
                            if ui.selectable_label(selected, text).clicked()
                            {
                                choice = Some(SaveChoice::Save(path));
                            }
                        }
                        for (text, place) in self.set_saves()
                        {
                            let selected = self.save_source.picked() == Some(&place);
                            if ui.selectable_label(selected, text).clicked()
                            {
                                choice = Some(SaveChoice::Save(place));
                            }
                        }
                        ui.separator();
                        if ui.selectable_label(false, "Another file...").clicked()
                        {
                            choice = Some(SaveChoice::Browse);
                        }
                    })
                    .response
                    .on_hover_text(&picked);
            });
            if ui.button("Reload").on_hover_text("Read the save and the game files again").clicked()
            {
                choice = Some(SaveChoice::Reload);
            }
            if status.is_loading
            {
                ui.spinner();
                ui.label(status.reading);
            }
            else if let Some(save) = status.shown
            {
                ui.add(egui::Label::new(egui::RichText::new(&save.origin).weak()).truncate())
                    .on_hover_text(save.place.describe());
            }
        });
        match choice
        {
            None => {}
            Some(SaveChoice::Newest) => self.save_source.follow_newest(),
            Some(SaveChoice::Save(path)) => self.save_source.pick(path),
            Some(SaveChoice::Browse) =>
            {
                if let Some(path) = rfd::FileDialog::new().set_title("Select a save file").pick_file()
                {
                    self.save_source.pick(path);
                }
            }
            Some(SaveChoice::Reload) =>
            {
                self.map_panel.reload_from_files();
                self.saves_changed_on_disk();
            }
        }
    }
}

fn picked_text(picked: Option<&SavePlace>, shown: Option<&SaveLabel>) -> String
{
    if let Some(name) = picked.and_then(|place| return place.path().file_name().map(std::ffi::OsStr::to_os_string))
    {
        return name.to_string_lossy().into_owned();
    }
    return shown.map_or_else(
        || return "Newest save".to_string(),
        |save| return format!("Newest: {}", save.file_name()),
    );
}
