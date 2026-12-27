//! The line over the checklist and the map that says what is waiting to be
//! written into the save, and writes it; and what was written last, with the way
//! back from it.

use eframe::egui::{self, CornerRadius, Margin, Stroke};
use super::icons::{ICON_SIDE, Icon, Weight, icon_button, labeled_button};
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
            self.written_marks_bar(ui);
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
        bar(ui, colors.accent).show(ui, |ui| {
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

    fn written_marks_bar(&mut self, ui: &mut egui::Ui)
    {
        let Some(written) = &self.completion.save_marks.written else
        {
            return;
        };
        let items = if written.count == 1 { "1 item".to_string() } else { format!("{} items", written.count) };
        let text = format!("{items} marked in {}", written.name);
        let (mut takes_back, mut closes) = (false, false);
        let colors = colors(ui);
        bar(ui, colors.done).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                Icon::Check.show(ui, ICON_SIDE, colors.done);
                ui.label(theme::strong(ui, text, theme::BODY_SIZE));
                let back = labeled_button(ui, Icon::Undo, "Put the save back", Weight::Plain);
                takes_back = back.on_hover_text("Make the save what it was before these marks. The save as it is now is kept too").clicked();
                closes = icon_button(ui, Icon::Close, "Hide this line").clicked();
            });
        });
        if takes_back
        {
            self.take_back_save_marks();
        }
        else if closes
        {
            self.completion.save_marks.written = None;
        }
    }
}

/// The frame of the line, in a shade of `color`.
fn bar(ui: &egui::Ui, color: egui::Color32) -> egui::Frame
{
    let colors = colors(ui);
    return egui::Frame::new()
        .fill(theme::mixed(colors.surface, color, 0.12))
        .stroke(Stroke::new(1.0_f32, theme::mixed(colors.line, color, 0.4)))
        .corner_radius(CornerRadius::same(theme::CARD_CORNER))
        .inner_margin(Margin::symmetric(14, 9));
}
