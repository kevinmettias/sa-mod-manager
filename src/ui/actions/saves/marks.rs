//! Writing the marked checklist items into the save, and going back to an
//! earlier revision of a save set.

use super::super::super::san_andreas_mod_ui::{SanAndreasModUi, SavePlace};
use crate::cli::saves::layout_edit::{LayoutEditReport, LayoutPatchOptions};
use crate::cli::saves::mark::{MarkedSave, WantedMarks, mark_items};
use crate::prelude::AppError;
use crate::workspace::save_write::OpenedSave;
use crate::workspace::{SaveRevisionTarget, activate_save_revision};

impl SanAndreasModUi
{
    pub(in crate::ui) fn write_save_marks(&mut self)
    {
        let Some(save) = self.completion.save_marks.save().cloned() else
        {
            return;
        };
        let marks = self.completion.save_marks.as_marks();
        let game_root = self.game_root();
        let written = save.place.read().and_then(|bytes| {
            let in_set = match &save.place
            {
                SavePlace::File(_) => None,
                SavePlace::InSet(stored) => Some(stored),
            };
            let options = LayoutPatchOptions { output: None, backup_dir: None };
            let wanted = WantedMarks { required: &[], fitting: &marks, left: &[] };
            return mark_items(OpenedSave { path: &save.path, bytes: &bytes, in_set }, Some(&game_root), wanted, options);
        });
        match written
        {
            Err(error) => self.record_error(error),
            Ok(MarkedSave { report, count }) =>
            {
                self.last_error = None;
                self.status = written_in_words(count, &report);
                self.completion.save_marks.clear();
                if let (true, Some(stored)) = (self.save_source.picked() == Some(&save.place), report.in_set)
                {
                    // The panels go on with the save as it is now.
                    self.save_source.pick(stored);
                }
                self.save_source.read_again();
                self.refresh_save_files();
            }
        }
    }

    /// Have the save set go on from an earlier revision again.
    pub(in crate::ui) fn go_back_to_revision(&mut self, set: &str, revision: &str)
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

fn written_in_words(count: usize, report: &LayoutEditReport) -> String
{
    let items = if count == 1 { "1 item".to_string() } else { format!("{count} items") };
    let kept = match (&report.in_set, &report.backup)
    {
        (Some(_), _) => "the next launch of this profile plays it".to_string(),
        (None, Some(backup)) => format!("the save as it was is kept as {backup}"),
        (None, None) => String::new(),
    };
    let notes = report.notes.iter().map(|note| return format!("; {note}")).collect::<String>();
    return format!("marked {items} in {}; {kept}{notes}", report.output);
}
