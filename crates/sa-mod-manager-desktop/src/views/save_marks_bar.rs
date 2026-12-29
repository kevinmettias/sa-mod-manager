//! The line over the checklist and the map that says what is waiting to be
//! written into the save, and writes it; and what was written last, with the way
//! back from it.

use eframe::egui::{self, CornerRadius, Margin, Stroke};
use super::hint::Explained;
use super::hints;
use super::icons::{ICON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::save_picker::readable_name;
use crate::theme::{self, colors};
use super::super::window::{ManagerWindow, ReviewFrom, SaveLabel, SavePlace};
use super::super::state::UiTab;

impl ManagerWindow
{
    /// Why nothing can be marked in this save as things are.
    pub(crate) fn marks_refused(&self, save: &SaveLabel) -> Option<&'static str>
    {
        if !self.save_source.is_chosen(save)
        {
            return Some("another save was chosen, and this is still the one before");
        }
        let (SavePlace::InSet(stored), Some(Ok(Some(history)))) = (&save.place, &self.save_panel.set) else
        {
            return None;
        };
        let is_earlier = history.set == stored.set && history.others().any(|revision| return revision.id == stored.revision);
        return is_earlier.then_some("it is in an earlier revision of the save set, and only the one the set goes on from can change");
    }

    pub(super) fn save_marks_bar(&mut self, ui: &mut egui::Ui)
    {
        let marks = &self.completion.save_marks;
        let Some(save) = marks.save().filter(|_| return marks.count() > 0) else
        {
            self.written_marks_bar(ui);
            return;
        };
        let count = marks.count();
        let target = match &save.place
        {
            SavePlace::File(path) => format!("The marks are meant for {}", path.display()),
            SavePlace::InSet(save) => format!(
                "The marks become a revision of the save set `{}`, which the next launch of the profile puts in the game's folder",
                save.set
            ),
        };
        let file = save.file_name();
        let here = readable_name(&file).unwrap_or("this save");
        let refused = self.marks_refused(save);
        let why_not = refused.map(|reason| return format!("These marks are for the save \u{201c}{}\u{201d}: {reason}", self.told_of(&save.place))).unwrap_or_default();
        let note = self.completion.checklist.as_ref().and_then(|checklist| return checklist.data.progress.mark_note.as_ref());
        let (mut write, mut discard) = (false, false);
        let colors = colors(ui);
        bar(ui, colors.accent).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let sign = Icon::Edit.show(ui, ICON_SIDE, colors.accent);
                let text = if count == 1 { format!("1 item to mark in {here}") } else { format!("{count} items to mark in {here}") };
                let words = ui.label(theme::strong(ui, text.as_str(), theme::BODY_SIZE));
                sign.union(words).explained(hints::saves::MARKS_WAITING.named(text));
                let button = ui.add_enabled_ui(refused.is_none(), |ui| return labeled_button(ui, Icon::Saves, "Apply to save\u{2026}", Weight::Main));
                write = button.inner.explained(hints::saves::MARKS_APPLY.now(target).refused(why_not)).clicked();
                discard = labeled_button(ui, Icon::Close, "Discard", Weight::Plain).explained(&hints::saves::MARKS_DISCARD).clicked();
                if matches!(self.tab, UiTab::Map)
                {
                    ui.label(theme::muted(ui, "The Completion page lists them all."));
                }
            });
            if refused.is_some()
            {
                ui.label(theme::muted(ui, format!("These marks are for the save \u{201c}{}\u{201d}, which is not the one that is chosen now.", self.told_of(&save.place))));
            }
            else if let Some(note) = note
            {
                ui.label(theme::muted(ui, note.as_str()));
            }
        });
        if write
        {
            self.review_staged(ReviewFrom::Marks, None);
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
                let sign = Icon::Check.show(ui, ICON_SIDE, colors.done);
                let words = ui.label(theme::strong(ui, text.as_str(), theme::BODY_SIZE));
                sign.union(words).explained(hints::saves::MARKS_WRITTEN.named(text));
                let back = labeled_button(ui, Icon::Undo, "Put the save back", Weight::Plain);
                takes_back = back.explained(&hints::saves::MARKS_BACK).clicked();
                closes = icon_button(ui, Icon::Close, &hints::saves::HIDE_LINE).clicked();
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
