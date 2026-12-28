//! Putting a save back as it was before marked items were written into it, and
//! going back to an earlier revision of a save set.

use super::super::super::window::{ManagerWindow, SavePlace, WrittenMarks};
use crate::workspace::save_editing::taking_back::last_edit;
use crate::prelude::AppError;
use crate::workspace::{SaveRevisionTarget, activate_save_revision};

impl ManagerWindow
{
    /// Write the marks, agreeing to everything that is asked.
    #[cfg(test)]
    pub(crate) fn write_save_marks(&mut self)
    {
        self.apply_everything(super::super::super::window::ReviewFrom::Marks, None);
    }

    /// Make the save what it was before the marks that were written last, unless
    /// something else changed it since.
    pub(crate) fn take_back_save_marks(&mut self)
    {
        let Some(WrittenMarks { place, name, edit: written, .. }) = self.completion.save_marks.written.clone() else
        {
            return;
        };
        let taken_back = last_edit(&place).and_then(|(bytes, edit)| {
            let Some(edit) = edit.filter(|edit| return *edit == written) else
            {
                return Ok(None);
            };
            return edit.take_back(&place, &bytes, Some(&self.game_root())).map(Some);
        });
        match taken_back
        {
            // The way back is still there, for once the game is closed.
            Err(error) => self.record_error(error),
            Ok(None) =>
            {
                self.completion.save_marks.written = None;
                self.record_error(AppError::Usage(format!("{name} changed since the marks were written, so nothing was taken back")));
            }
            Ok(Some(taken_back)) =>
            {
                self.last_error = None;
                self.status = format!("{name} is what it was before the marks");
                self.completion.save_marks.written = None;
                self.go_on_with_save(&place, taken_back.place);
                self.save_source.read_again();
                self.refresh_save_files();
            }
        }
    }

    /// The panels that show the save `before` go on with it as it is now.
    pub(crate) fn go_on_with_save(&mut self, before: &SavePlace, now: SavePlace)
    {
        if self.save_source.picked() == Some(before)
        {
            self.save_source.pick(now);
        }
    }

    /// Have the save set go on from an earlier revision again.
    pub(crate) fn go_back_to_revision(&mut self, set: &str, revision: &str)
    {
        let game_root = self.game_root();
        let target = SaveRevisionTarget { game_root: &game_root, set, revision_id: revision };
        let activated: Result<_, AppError> = activate_save_revision(&target);
        match activated
        {
            Err(error) => self.record_error(error),
            Ok(revision) =>
            {
                self.last_error = None;
                self.status = format!("save set `{set}` goes on from revision {}", revision.id);
                self.save_source.read_again();
                self.refresh_save_files();
            }
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::super::super::super::window::{SaveLabel, Wish};
    use super::*;
    use std::path::Path;

    fn window_on_sample(root: &Path) -> (ManagerWindow, SaveLabel)
    {
        std::fs::create_dir_all(root).expect("create the fixture");
        std::fs::write(root.join("SR2_pc.exe"), b"game").expect("write the program of the game");
        let path = root.join("played.bbsave");
        let fixture = crate::test_support::repository_root().join("packages/saints-row-2/fixtures/progress_fixture.bbsave");
        std::fs::copy(fixture, &path).expect("copy a save");
        let mut ui = ManagerWindow::new(root.to_path_buf(), crate::preferences::UiPreferences::default());
        ui.save_source.pick(path.clone());
        return (ui, SaveLabel { place: path.clone().into(), path, origin: String::new(), is_picked: true, doubt: None });
    }

    fn mark(ui: &mut ManagerWindow, save: &SaveLabel, item: &str)
    {
        ui.completion.save_marks.want(save, "tags", item, Wish { done: true, is_done: false });
        ui.write_save_marks();
        assert!(ui.last_error.is_none(), "{:?}", ui.last_error);
    }

    #[test]
    fn marks_for_a_save_that_is_no_longer_chosen_are_not_written()
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-marks-other-{}", std::process::id()));
        let (mut ui, save) = window_on_sample(&root);
        let before = std::fs::read(&save.path).expect("read the save");
        ui.completion.save_marks.want(&save, "tags", "tagging_spots_spot01", Wish { done: true, is_done: false });
        // The checklist still shows the first one while this one is read.
        ui.save_source.pick(root.join("another.bbsave"));
        ui.write_save_marks();
        assert_eq!(std::fs::read(&save.path).expect("read the save"), before);
        assert!(format!("{:?}", ui.last_error).contains("another save was chosen"), "{:?}", ui.last_error);
        assert_eq!(ui.completion.save_marks.count(), 1, "they are there again with the save");
        // The newest save is not the one that was picked either.
        ui.save_source.follow_newest();
        assert!(ui.marks_refused(&save).is_some());
        ui.save_source.pick(save.path.clone());
        assert_eq!(ui.marks_refused(&save), None);
        std::fs::remove_dir_all(&root).expect("remove the fixture");
    }

    #[test]
    fn written_marks_are_taken_back_unless_the_save_changed_since()
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-marks-back-{}", std::process::id()));
        let (mut ui, save) = window_on_sample(&root);
        let read = || return std::fs::read(&save.path).expect("read the save");
        let before = read();
        mark(&mut ui, &save, "tagging_spots_spot01");
        assert_ne!(read(), before);
        assert_eq!(ui.completion.save_marks.written.as_ref().map(|written| return written.count), Some(1));
        ui.take_back_save_marks();
        assert!(ui.last_error.is_none(), "{:?}", ui.last_error);
        assert_eq!(read(), before);
        assert!(ui.completion.save_marks.written.is_none(), "there is nothing more to take back");

        // The game saves over it, and that is not thrown away.
        mark(&mut ui, &save, "tagging_spots_spot01");
        std::fs::write(&save.path, &before).expect("save again");
        ui.take_back_save_marks();
        assert_eq!(read(), before);
        assert!(format!("{:?}", ui.last_error).contains("changed since the marks were written"), "{:?}", ui.last_error);
        std::fs::remove_dir_all(&root).expect("remove the fixture");
    }
}
