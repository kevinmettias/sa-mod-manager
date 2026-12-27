//! The line over the checklist and the map that says what is waiting to be
//! written into the save, and writes it.

use eframe::egui::{self, CornerRadius, Margin, Stroke};
use super::icons::{ICON_SIDE, Icon, Weight, labeled_button};
use crate::theme::{self, colors};
use super::super::window::{ManagerWindow, SavePlace};
use super::super::state::UiTab;

impl ManagerWindow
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
        let colors = colors(ui);
        let frame = egui::Frame::new()
            .fill(theme::mixed(colors.surface, colors.accent, 0.12))
            .stroke(Stroke::new(1.0_f32, theme::mixed(colors.line, colors.accent, 0.4)))
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(Margin::symmetric(14, 9));
        frame.show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                Icon::Edit.show(ui, ICON_SIDE, colors.accent);
                let text = if count == 1 { "1 item to mark".to_string() } else { format!("{count} items to mark") };
                ui.label(theme::strong(ui, text, theme::BODY_SIZE));
                write = labeled_button(ui, Icon::Saves, &format!("Write to {name}"), Weight::Main).on_hover_text(hint).clicked();
                discard = labeled_button(ui, Icon::Close, "Discard", Weight::Plain).clicked();
                if matches!(self.tab, UiTab::Map)
                {
                    ui.label(theme::muted(ui, "The Completion page lists them all."));
                }
            });
            if let Some(note) = note
            {
                ui.label(theme::muted(ui, note.as_str()));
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
