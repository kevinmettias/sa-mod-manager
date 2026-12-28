//! What happens to staged changes when the user leaves: closes the manager or the
//! save editor, opens another game or profile, or chooses another save. None of it
//! drops a change without a word.

use super::ManagerWindow;
use super::apply_review::ReviewFrom;
use super::save_marks::is_same_save;
use super::save_source::SavePlace;
use eframe::egui;
use std::path::PathBuf;

/// What the user was about to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Leaving
{
    Manager,
    Game { root: PathBuf, profile: String },
    /// Another save for the checklist and the map; `None` follows the newest.
    Save(Option<SavePlace>),
    Editor,
}

/// The question that is open, and what waits for the changes to be written.
#[derive(Default)]
pub(crate) struct LeavingState
{
    pub(crate) question: Option<Leaving>,
    after_apply: Option<Leaving>,
    /// The user has decided, and the window may close.
    is_closing: bool,
}

impl LeavingState
{
    /// The review was left without writing: the user stays.
    pub(crate) fn stay(&mut self)
    {
        self.question = None;
        self.after_apply = None;
    }
}

impl ManagerWindow
{
    fn has_staged(&self) -> bool
    {
        return !self.save_editor.edits.is_empty() || self.completion.save_marks.count() > 0;
    }

    /// Whether staged changes would be lost by it.
    fn is_kept_by(&self, leaving: &Leaving) -> bool
    {
        return match leaving
        {
            Leaving::Manager | Leaving::Game { .. } => self.has_staged(),
            Leaving::Save(_) => self.completion.save_marks.count() > 0,
            Leaving::Editor => !self.save_editor.edits.is_empty(),
        };
    }

    /// How many changes wait, for the question.
    pub(crate) fn staged_count(&self, leaving: &Leaving) -> usize
    {
        let marks = self.completion.save_marks.count();
        let editor = &self.save_editor;
        let edits = editor.loaded.as_ref().map_or(0, |loaded| return loaded.count(editor.edits.iter().map(|(address, _)| return address)));
        return match leaving
        {
            Leaving::Manager | Leaving::Game { .. } => marks.saturating_add(edits),
            Leaving::Save(_) => marks,
            Leaving::Editor => edits,
        };
    }

    /// Keep the window open when it is closed over staged changes, and ask.
    pub(crate) fn ask_before_closing(&mut self, context: &egui::Context)
    {
        let is_closed = context.input(|input| return input.viewport().close_requested());
        if !is_closed || self.leaving.is_closing || !self.has_staged()
        {
            return;
        }
        context.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.leaving.question = Some(Leaving::Manager);
    }

    /// Stay with the game and the profile that are open when another one is chosen
    /// over staged changes, and ask. Returns whether it stays.
    pub(super) fn stays_with_the_open_game(&mut self) -> bool
    {
        let wanted = Leaving::Game { root: self.game_root(), profile: self.selected_profile.clone() };
        let Some((root, profile)) = self.save_source.opened_for().cloned() else
        {
            return false;
        };
        if wanted == (Leaving::Game { root: root.clone(), profile: profile.clone() }) || !self.has_staged()
        {
            return false;
        }
        let typed = self.inputs.game_root.clone();
        self.open_game_and_profile(root, profile.clone());
        if self.selected_profile != profile
        {
            // It is gone, such as after it was renamed, so nobody can stay with it.
            if let Leaving::Game { profile, .. } = wanted
            {
                self.open_game_and_profile(PathBuf::from(typed), profile);
            }
            return false;
        }
        self.leaving.question = Some(wanted);
        return true;
    }

    fn open_game_and_profile(&mut self, root: PathBuf, profile: String)
    {
        self.inputs.game_root = root.display().to_string();
        self.profile_game = root;
        self.selected_profile = profile;
        self.refresh();
    }

    /// Show another save on the checklist and the map, once the user has decided
    /// about marks that wait; `None` follows the newest one.
    pub(crate) fn choose_save(&mut self, save: Option<SavePlace>)
    {
        let is_same = match (&save, self.save_source.picked())
        {
            (Some(wanted), Some(picked)) => is_same_save(wanted, picked),
            (None, None) => true,
            _ => false,
        };
        let leaving = Leaving::Save(save);
        if !is_same && self.is_kept_by(&leaving)
        {
            self.leaving.question = Some(leaving);
            return;
        }
        self.leave(leaving, None);
    }

    /// Close the save editor, once the user has decided about edits that wait.
    pub(crate) fn close_editor(&mut self)
    {
        if self.is_kept_by(&Leaving::Editor)
        {
            self.leaving.question = Some(Leaving::Editor);
            return;
        }
        self.save_editor.open = false;
    }

    /// Show the changes for writing, and go on leaving once they are written.
    pub(crate) fn apply_then_leave(&mut self, leaving: Leaving)
    {
        self.leaving.question = None;
        let has_marks = self.completion.save_marks.count() > 0;
        let from = match leaving
        {
            Leaving::Editor => ReviewFrom::Editor,
            Leaving::Save(_) => ReviewFrom::Marks,
            _ if has_marks => ReviewFrom::Marks,
            _ => ReviewFrom::Editor,
        };
        self.leaving.after_apply = Some(leaving);
        self.review_staged(from, None);
        if self.apply_review.is_none()
        {
            // The reason is on the page that the changes are from.
            self.leaving.stay();
        }
    }

    /// The changes of one save are written. Those of another one may still wait.
    pub(super) fn leave_after_apply(&mut self)
    {
        let Some(leaving) = self.leaving.after_apply.take() else
        {
            return;
        };
        if self.is_kept_by(&leaving)
        {
            self.leaving.question = Some(leaving);
            return;
        }
        self.leave(leaving, None);
    }

    /// Drop the changes that the user is about to leave behind, and go.
    pub(crate) fn drop_and_leave(&mut self, leaving: Leaving, context: &egui::Context)
    {
        if !matches!(leaving, Leaving::Editor)
        {
            self.completion.save_marks.clear();
        }
        if !matches!(leaving, Leaving::Save(_))
        {
            let _ = self.save_editor.edits.discard_all();
        }
        self.leave(leaving, Some(context));
    }

    /// Do what the user was about to do. The window closes itself in the next
    /// frame when no `context` is at hand.
    pub(crate) fn leave(&mut self, leaving: Leaving, context: Option<&egui::Context>)
    {
        self.leaving.stay();
        match leaving
        {
            Leaving::Manager =>
            {
                self.leaving.is_closing = true;
                if let Some(context) = context
                {
                    context.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Leaving::Game { root, profile } => self.open_game_and_profile(root, profile),
            Leaving::Save(Some(place)) => self.save_source.pick(place),
            Leaving::Save(None) => self.save_source.follow_newest(),
            Leaving::Editor => self.save_editor.open = false,
        }
    }

    /// Close the window after the changes were written, when it waited for that.
    pub(crate) fn close_when_decided(&mut self, context: &egui::Context)
    {
        if self.leaving.is_closing
        {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::super::save_marks::Wish;
    use super::super::{SaveLabel, UiPreferences};
    use super::*;

    fn window_with_a_mark(name: &str) -> (ManagerWindow, SaveLabel)
    {
        let root = crate::test_support::test_fixture_root(name);
        let path = root.join("played.sav");
        let mut ui = ManagerWindow::new(root, UiPreferences::default());
        ui.follow_open_game();
        ui.save_source.pick(path.clone());
        let save = SaveLabel { place: path.clone().into(), path, origin: String::new(), is_picked: true, doubt: None };
        ui.completion.save_marks.want(&save, "tags", "one", Wish { done: true, is_done: false });
        return (ui, save);
    }

    #[test]
    fn another_save_waits_for_a_word_about_the_marks()
    {
        let (mut ui, save) = window_with_a_mark("leaving-save");
        ui.choose_save(Some(save.place.clone()));
        assert!(ui.leaving.question.is_none(), "it is the save that is shown");
        let other = SavePlace::from(PathBuf::from("other.sav"));
        ui.choose_save(Some(other.clone()));
        assert_eq!(ui.leaving.question, Some(Leaving::Save(Some(other.clone()))));
        assert_eq!(ui.save_source.picked(), Some(&save.place));
        ui.leaving.stay();
        assert_eq!(ui.completion.save_marks.count(), 1);

        ui.drop_and_leave(Leaving::Save(Some(other.clone())), &egui::Context::default());
        assert_eq!(ui.completion.save_marks.count(), 0);
        assert_eq!(ui.save_source.picked(), Some(&other));
        ui.choose_save(None);
        assert_eq!(ui.save_source.picked(), None, "nothing waits any more");
    }

    #[test]
    fn another_game_does_not_open_over_the_marks_of_this_one()
    {
        let (mut ui, _) = window_with_a_mark("leaving-game");
        let here = ui.game_root();
        let there = crate::test_support::test_fixture_root("leaving-game-other");
        ui.inputs.game_root = there.display().to_string();
        ui.follow_open_game();
        assert_eq!(ui.game_root(), here);
        assert_eq!(ui.completion.save_marks.count(), 1);
        let leaving = ui.leaving.question.clone().expect("it asks");
        assert!(matches!(&leaving, Leaving::Game { root, .. } if *root == there), "{leaving:?}");
        ui.follow_open_game();
        assert_eq!(ui.completion.save_marks.count(), 1, "asking changes nothing");

        ui.drop_and_leave(leaving, &egui::Context::default());
        ui.follow_open_game();
        assert_eq!(ui.game_root(), there);
        assert_eq!(ui.completion.save_marks.count(), 0);
        assert!(ui.leaving.question.is_none());
    }

    #[test]
    fn the_window_closes_over_marks_only_when_the_user_says_so()
    {
        let (mut ui, _) = window_with_a_mark("leaving-window");
        let closing = |ui: &mut ManagerWindow| -> bool {
            let mut input = egui::RawInput::default();
            input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
            let output = egui::Context::default().run(input, |context| ui.ask_before_closing(context));
            let commands = output.viewport_output.get(&egui::ViewportId::ROOT).map(|view| return view.commands.clone()).unwrap_or_default();
            return !commands.contains(&egui::ViewportCommand::CancelClose);
        };
        assert!(!closing(&mut ui));
        assert_eq!(ui.leaving.question, Some(Leaving::Manager));
        ui.leaving.stay();
        assert!(!closing(&mut ui), "it asks again");
        ui.drop_and_leave(Leaving::Manager, &egui::Context::default());
        assert!(closing(&mut ui));
    }
}
