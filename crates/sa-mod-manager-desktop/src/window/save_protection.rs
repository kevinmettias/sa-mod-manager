//! Whether the user has said that a save may be changed. Every save is protected
//! until then: a stray click stages nothing, and what it would have changed waits
//! for the answer.

use super::ManagerWindow;
use super::save_editor::HeldBack;
use super::save_marks::{MarkWish, Wish, is_same_save};
use super::save_source::{SaveLabel, SavePlace};

/// The saves that may be changed, and the question that is asked before the first
/// change of one.
#[derive(Default)]
pub(crate) struct SaveProtection
{
    changing: Vec<SavePlace>,
    /// Not asked about again until the manager is closed.
    unasked: Vec<SavePlace>,
    pub(crate) question: Option<StartQuestion>,
}

/// "Change this save?", asked once for each save.
pub(crate) struct StartQuestion
{
    pub(crate) place: SavePlace,
    /// The file name of the save.
    pub(crate) name: String,
    waits: Tried,
    pub(crate) not_again: bool,
}

/// What the user did before they were asked. It is done when they agree.
enum Tried
{
    /// They clicked on the word "Protected".
    Nothing,
    Marks(Box<SaveLabel>, Vec<MarkWish>),
    Edits(HeldBack),
}

impl SaveProtection
{
    pub(crate) fn may_change(&self, place: &SavePlace) -> bool
    {
        return self.changing.iter().chain(&self.unasked).any(|known| return is_same_save(known, place));
    }

    pub(crate) fn allow(&mut self, place: SavePlace, not_again: bool)
    {
        if not_again
        {
            self.unasked.push(place);
        }
        else if !self.may_change(&place)
        {
            self.changing.push(place);
        }
    }

    fn protect(&mut self, place: &SavePlace)
    {
        self.changing.retain(|known| return !is_same_save(known, place));
        self.unasked.retain(|known| return !is_same_save(known, place));
    }

    /// The changes of a save are written, under this place from now on: the next
    /// change of it is asked about again, unless the user wanted no more questions.
    pub(crate) fn written(&mut self, before: &SavePlace, now: &SavePlace)
    {
        let is_unasked = self.unasked.iter().any(|known| return is_same_save(known, before));
        self.protect(before);
        if is_unasked
        {
            self.unasked.push(now.clone());
        }
    }
}

impl ManagerWindow
{
    /// [`Self::stage_marks`] for one item.
    pub(crate) fn stage_mark(&mut self, save: &SaveLabel, category: &str, item: &str, wish: Wish)
    {
        self.stage_marks(save, vec![MarkWish { category: category.to_string(), item: item.to_string(), wish }]);
    }

    /// Stage marks for a save, or ask first when it is protected.
    pub(crate) fn stage_marks(&mut self, save: &SaveLabel, marks: Vec<MarkWish>)
    {
        if self.protection.may_change(&save.place)
        {
            for MarkWish { category, item, wish } in marks
            {
                self.completion.save_marks.want(save, &category, &item, wish);
            }
            return;
        }
        let name = save.file_name();
        self.ask_to_start(save.place.clone(), name, Tried::Marks(Box::new(save.clone()), marks));
    }

    /// Ask for the changes that the editor held back.
    pub(crate) fn ask_for_held_edits(&mut self)
    {
        let Some(held) = self.save_editor.edits.take_held() else
        {
            return;
        };
        let Some(loaded) = &self.save_editor.loaded else
        {
            return;
        };
        let name = loaded.path.file_name().map(|name| return name.to_string_lossy().into_owned()).unwrap_or_default();
        self.ask_to_start(loaded.place.clone(), name, Tried::Edits(held));
    }

    /// The user clicked on the word that says how a save stands: ask whether it may
    /// be changed, or protect it again.
    pub(crate) fn turn_protection(&mut self, place: &SavePlace, name: &str)
    {
        if !self.protection.may_change(place)
        {
            self.ask_to_start(place.clone(), name.to_string(), Tried::Nothing);
        }
        else if !self.has_staged_for(place)
        {
            self.protection.protect(place);
        }
    }

    fn ask_to_start(&mut self, place: SavePlace, name: String, waits: Tried)
    {
        self.protection.question = Some(StartQuestion { place, name, waits, not_again: false });
    }

    /// Do what the user tried, now that they have agreed to it.
    pub(crate) fn start_changing(&mut self)
    {
        let Some(StartQuestion { place, waits, not_again, .. }) = self.protection.question.take() else
        {
            return;
        };
        self.protection.allow(place, not_again);
        match waits
        {
            Tried::Nothing => {}
            Tried::Marks(save, marks) => self.stage_marks(&save, marks),
            Tried::Edits(held) =>
            {
                let editor = &mut self.save_editor;
                editor.edits.protect(false);
                if let Some(label) = editor.edits.stage_held(held)
                {
                    editor.message = Some(format!("Staged {label}. Nothing is written until you apply it to the save."));
                }
            }
        }
    }

    /// Whether changes of this save wait to be written.
    pub(crate) fn has_staged_for(&self, place: &SavePlace) -> bool
    {
        let editor = &self.save_editor;
        let is_edited = !editor.edits.is_empty() && editor.loaded.as_ref().is_some_and(|loaded| return is_same_save(&loaded.place, place));
        let marks = &self.completion.save_marks;
        return is_edited || (marks.count() > 0 && marks.save().is_some_and(|save| return is_same_save(&save.place, place)));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::path::PathBuf;

    fn window(name: &str) -> (ManagerWindow, SaveLabel)
    {
        let root = crate::test_support::test_fixture_root(name);
        let path = root.join("played.sav");
        let ui = ManagerWindow::new(root, crate::preferences::UiPreferences::default());
        return (ui, SaveLabel { place: path.clone().into(), path, origin: String::new(), is_picked: true, doubt: None });
    }

    fn tick() -> Vec<MarkWish>
    {
        return vec![MarkWish { category: "tags".to_string(), item: "one".to_string(), wish: Wish { done: true, is_done: false } }];
    }

    #[test]
    fn a_click_stages_nothing_before_the_user_agrees()
    {
        let (mut ui, save) = window("protection-click");
        ui.stage_marks(&save, tick());
        assert_eq!(ui.completion.save_marks.count(), 0);
        ui.protection.question = None;
        assert_eq!(ui.completion.save_marks.count(), 0, "the question was turned down");

        ui.stage_marks(&save, tick());
        ui.start_changing();
        assert_eq!(ui.completion.save_marks.count(), 1, "the click counts once it is allowed");
        ui.turn_protection(&save.place, "played.sav");
        assert!(ui.protection.may_change(&save.place), "it stays open while a change waits");
        ui.completion.save_marks.clear();
        ui.turn_protection(&save.place, "played.sav");
        assert!(!ui.protection.may_change(&save.place) && ui.protection.question.is_none());
        ui.turn_protection(&save.place, "played.sav");
        ui.start_changing();
        assert!(ui.protection.may_change(&save.place));
    }

    #[test]
    fn a_written_save_is_protected_again_unless_nobody_wants_to_be_asked()
    {
        let (mut ui, save) = window("protection-again");
        ui.stage_marks(&save, tick());
        ui.start_changing();
        ui.protection.written(&save.place, &save.place);
        assert!(!ui.protection.may_change(&save.place));

        ui.stage_marks(&save, tick());
        ui.protection.question.as_mut().expect("it asks again").not_again = true;
        ui.start_changing();
        let renamed: SavePlace = PathBuf::from("renamed.sav").into();
        ui.protection.written(&save.place, &renamed);
        assert!(ui.protection.may_change(&renamed) && !ui.protection.may_change(&save.place));
        ui.turn_protection(&renamed, "renamed.sav");
        assert!(!ui.protection.may_change(&renamed), "the user can always protect it again");
    }
}
