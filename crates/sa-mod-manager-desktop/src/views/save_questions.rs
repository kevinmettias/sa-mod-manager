//! What is asked about a save before it can change, and before changes that wait
//! are left behind; and the word that says whether a save is protected.

use eframe::egui::{self, vec2};
use super::super::window::{Leaving, ManagerWindow, SavePlace};
use super::chips::Chip;
use super::hint::{Explained, Said};
use super::hints;
use super::icons::{ICON_SIDE, Icon, Weight, labeled_button};
use super::page_parts::told;
use super::save_editor::changes;
use crate::theme::{self, colors};

const QUESTION_WIDTH: f32 = 500.0;

/// What happens once the user starts changing a save, one step each.
const STEPS: [(Icon, &str); 3] = [
    (Icon::Edit, "Nothing is written yet. Your changes are collected, and each can be taken back."),
    (Icon::Check, "\"Apply to save\" shows them all, says what could break the save or the game, and writes them only when you press it there."),
    (Icon::Undo, "The save as it is now is kept as a backup first, and can be put back."),
];

/// A dialog with a heading; returns what was answered, and whether it was left
/// without an answer.
pub(super) fn dialog<Answer>(
    context: &egui::Context,
    (id, width): (&str, f32),
    (icon, title): (Icon, Said<'_>),
    draw: impl FnOnce(&mut egui::Ui) -> Option<Answer>,
) -> (Option<Answer>, bool)
{
    let modal = egui::Modal::new(egui::Id::new(id)).show(context, |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
        ui.horizontal(|ui| {
            let color = colors(ui).accent;
            let sign = icon.show(ui, ICON_SIDE * 1.2, color);
            let words = ui.label(theme::strong(ui, title.name(), theme::TITLE_SIZE));
            sign.union(words).explained(title);
        });
        return draw(ui);
    });
    let is_left = modal.should_close();
    return (modal.inner, is_left);
}

/// The word that says how a save stands. A click changes it, once the user has
/// agreed to that.
pub(super) fn protection_chip(ui: &mut egui::Ui, is_changing: bool, has_staged: bool) -> bool
{
    let (chip, said) = match (is_changing, has_staged)
    {
        (false, _) => (Chip::new("Protected", false).icon(Icon::Shield), Said::from(&hints::saves::PROTECTED)),
        (true, true) => (
            Chip::new("Changing", true).icon(Icon::LockOpen),
            hints::saves::CHANGING.refused("Changes wait for this save. Apply or drop them, and it can be protected again"),
        ),
        (true, false) => (Chip::new("Changing", true).icon(Icon::LockOpen), Said::from(&hints::saves::CHANGING)),
    };
    return chip.show(ui).explained(said).clicked();
}

impl ManagerWindow
{
    /// The word for the save that a page shows.
    pub(super) fn protection_of(&mut self, ui: &mut egui::Ui, place: &SavePlace, name: &str)
    {
        if protection_chip(ui, self.protection.may_change(place), self.has_staged_for(place))
        {
            self.turn_protection(place, name);
        }
    }

    /// "Change this save?", before the first change of a protected one.
    pub(crate) fn start_question(&mut self, context: &egui::Context)
    {
        let Some(question) = &mut self.protection.question else
        {
            return;
        };
        let (name, place) = (question.name.clone(), question.place.in_short());
        let whole_place = question.place.describe();
        let not_again = &mut question.not_again;
        let title = Said::from(&hints::saves::START_QUESTION);
        let (answer, is_left) = dialog(context, ("start_changing", QUESTION_WIDTH), (Icon::Lock, title), |ui| {
            let asked = ui.label(theme::strong(ui, &name, theme::BODY_SIZE));
            asked.explained(hints::saves::ASKED_SAVE.named(name.as_str()).about(whole_place.as_str()));
            told(ui, &place);
            for (icon, step) in STEPS
            {
                ui.horizontal_top(|ui| {
                    let color = colors(ui).muted;
                    icon.show(ui, ICON_SIDE, color);
                    ui.add(egui::Label::new(step).wrap());
                });
            }
            ui.checkbox(not_again, "Do not ask again for this save until the manager is closed").explained(&hints::saves::NOT_AGAIN);
            return ui
                .horizontal(|ui| {
                    let starts = labeled_button(ui, Icon::Edit, "Start changing this save", Weight::Main).explained(&hints::saves::START_CHANGING).clicked();
                    let stops = labeled_button(ui, Icon::Close, "Cancel", Weight::Plain).explained(&hints::window::CANCEL).clicked();
                    return if starts { Some(true) } else { stops.then_some(false) };
                })
                .inner;
        });
        match answer
        {
            Some(true) => self.start_changing(),
            Some(false) => self.protection.question = None,
            None if is_left => self.protection.question = None,
            None => {}
        }
    }

    /// What is to become of the changes that wait, when the user leaves.
    pub(crate) fn leaving_question(&mut self, context: &egui::Context)
    {
        self.close_when_decided(context);
        let Some(leaving) = self.leaving.question.clone() else
        {
            return;
        };
        let count = self.staged_count(&leaving);
        let (title, drops) = match &leaving
        {
            Leaving::Manager => ("Close the manager?", "Drop them and close"),
            Leaving::Game { .. } => ("Open another game or profile?", "Drop them and go on"),
            Leaving::Save(_) => ("Show another save?", "Drop them and go on"),
            Leaving::Editor => ("Close the save editor?", "Drop them"),
        };
        let (answer, is_left) = dialog(context, ("leaving_changes", QUESTION_WIDTH), (Icon::Warning, hints::saves::LEAVING.named(title)), |ui| {
            let wait = if count == 1 { "waits" } else { "wait" };
            ui.add(egui::Label::new(format!("{} {wait} to be written to the save. Nothing of it is in the save yet.", changes(count))).wrap());
            return ui
                .horizontal_wrapped(|ui| {
                    let mut answer = None;
                    if labeled_button(ui, Icon::Saves, "Apply to save\u{2026}", Weight::Main).explained(&hints::saves::LEAVE_APPLY).clicked()
                    {
                        answer = Some(LeavingAnswer::Apply);
                    }
                    if labeled_button(ui, Icon::Remove, drops, Weight::Plain).explained(hints::saves::LEAVE_DROP.named(drops)).clicked()
                    {
                        answer = Some(LeavingAnswer::Drop);
                    }
                    if leaving == Leaving::Editor
                        && labeled_button(ui, Icon::Clock, "Keep them for later", Weight::Plain).explained(&hints::saves::KEEP_LATER).clicked()
                    {
                        answer = Some(LeavingAnswer::Keep);
                    }
                    if labeled_button(ui, Icon::Edit, "Go on changing", Weight::Plain).explained(&hints::saves::STAY).clicked()
                    {
                        answer = Some(LeavingAnswer::Stay);
                    }
                    return answer;
                })
                .inner;
        });
        match answer
        {
            Some(LeavingAnswer::Apply) => self.apply_then_leave(leaving),
            Some(LeavingAnswer::Drop) => self.drop_and_leave(leaving, context),
            Some(LeavingAnswer::Keep) => self.leave(leaving, None),
            Some(LeavingAnswer::Stay) => self.leaving.stay(),
            None if is_left => self.leaving.stay(),
            None => {}
        }
    }
}

enum LeavingAnswer
{
    Apply,
    Drop,
    Keep,
    Stay,
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::shown_words::{press, shown_words};
    use crate::window::{MarkWish, SaveLabel, Wish};
    use crate::preferences::UiPreferences;

    fn window(name: &str) -> (ManagerWindow, SaveLabel)
    {
        let root = crate::test_support::test_fixture_root(name);
        let path = root.join("played.sav");
        let ui = ManagerWindow::new(root, UiPreferences::default());
        return (ui, SaveLabel { place: path.clone().into(), path, origin: String::new(), is_picked: true, doubt: None });
    }

    fn tick(ui: &mut ManagerWindow, save: &SaveLabel)
    {
        let wish = Wish { done: true, is_done: false };
        ui.stage_marks(save, vec![MarkWish { category: "tags".to_string(), item: "one".to_string(), wish }]);
    }

    #[test]
    fn the_first_change_is_asked_about_in_plain_words()
    {
        let (mut ui, save) = window("question-start");
        tick(&mut ui, &save);
        let words = shown_words(|context| ui.start_question(context));
        for told in ["Change this save?", "played.sav", "Nothing is written yet", "kept as a backup", "Do not ask again for this save", "Cancel"]
        {
            assert!(words.contains(told), "{told}: {words}");
        }
        press(|context| ui.start_question(context), "Cancel");
        assert!(ui.protection.question.is_none());
        assert_eq!(ui.completion.save_marks.count(), 0);

        tick(&mut ui, &save);
        press(|context| ui.start_question(context), "Start changing this save");
        assert_eq!(ui.completion.save_marks.count(), 1);
        assert_eq!(shown_words(|context| ui.start_question(context)), "", "it asks once");
    }

    #[test]
    fn leaving_changes_behind_is_asked_about()
    {
        let (mut ui, save) = window("question-leaving");
        ui.save_source.pick(save.path.clone());
        tick(&mut ui, &save);
        ui.start_changing();
        ui.choose_save(None);
        let words = shown_words(|context| ui.leaving_question(context));
        assert!(words.contains("Show another save?") && words.contains("1 change waits"), "{words}");
        assert!(!words.contains("Keep them for later"), "marks are lost with their save");
        press(|context| ui.leaving_question(context), "Go on changing");
        assert_eq!((ui.completion.save_marks.count(), ui.save_source.picked()), (1, Some(&save.place)));
        ui.choose_save(None);
        press(|context| ui.leaving_question(context), "Drop them and go on");
        assert_eq!((ui.completion.save_marks.count(), ui.save_source.picked()), (0, None));
    }
}
