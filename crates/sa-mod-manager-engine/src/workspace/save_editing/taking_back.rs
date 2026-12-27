//! Taking an edit back: the save is again what it was before the edit. That is
//! an edit of its own, so nothing is lost by it, and the ones before it can be
//! taken back after it, one by one.

use crate::prelude::{AppError, Path, PathBuf};
use crate::workspace::content_identity::sha256_bytes;
use crate::workspace::save_write::edit_log::edits_of;
use crate::workspace::save_write::{OpenedSave, WrittenSave};
use crate::workspace::saves::SavePlace;
use super::running_session::refuse_running_save;

/// How the reason of an edit begins that took another one back.
const TAKEN_BACK: &str = "taken back: ";

/// The edit that made a save what it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenEdit
{
    /// What it changed, in words.
    pub reason: String,
    pub edited_unix: u64,
    /// The save as it was before.
    pub before: SavePlace,
    /// What a file with it has to hold. A save set checks its own.
    before_sha256: Option<String>,
}

impl WrittenEdit
{
    /// The edit that made the save at `place` with these bytes; `None` when the
    /// game wrote it. An edit that took another one back does not count: before
    /// it is the edit it took back.
    pub fn of(place: &SavePlace, bytes: &[u8]) -> Result<Option<Self>, AppError>
    {
        let path = match place
        {
            SavePlace::InSet(save) => return Ok(save.edit_that_made_it(is_taking_back)?.map(|(revision, before)| {
                return Self {
                    reason: revision.reason,
                    edited_unix: revision.captured_unix,
                    before: SavePlace::InSet(before),
                    before_sha256: None,
                };
            })),
            SavePlace::File(path) => path,
        };
        let now = sha256_bytes(bytes);
        let found = edits_of(path).into_iter().rev().find(|edit| {
            return edit.record.after_sha256 == now && !is_taking_back(&edit.record.reason);
        });
        return Ok(found.map(|edit| {
            return Self {
                reason: edit.record.reason,
                edited_unix: edit.record.edited_unix,
                before: SavePlace::File(edit.before),
                before_sha256: Some(edit.record.before_sha256),
            };
        }));
    }

    /// What it changed, without the word that it is an edit.
    pub fn what(&self) -> &str
    {
        return self.reason.strip_prefix("edited: ").unwrap_or(&self.reason);
    }

    /// Make the save at `place`, which has these bytes, what it was before the edit.
    pub fn take_back(&self, place: &SavePlace, bytes: &[u8], game_root: Option<&Path>) -> Result<TakenBack, AppError>
    {
        let path = place.path();
        let (in_set, destination) = match place
        {
            SavePlace::InSet(save) => (Some(save), PathBuf::from(self.before.file_name())),
            SavePlace::File(path) => (None, path.with_file_name(self.before.file_name())),
        };
        if let (None, Some(game_root)) = (in_set, game_root)
        {
            refuse_running_save(game_root, &path)?;
        }
        let before = self.before.read()?;
        if self.before_sha256.as_ref().is_some_and(|sha256| return *sha256 != sha256_bytes(&before))
        {
            return Err(AppError::Tool(format!(
                "{} is not the save it was, so nothing was written",
                self.before.describe()
            )));
        }
        let opened = OpenedSave { path: &path, bytes, in_set };
        let written = opened.replace(&destination, &before, None, &format!("{TAKEN_BACK}{}", self.reason))?;
        let place = match &written.in_set
        {
            Some(save) => SavePlace::InSet(save.clone()),
            None => SavePlace::File(destination),
        };
        return Ok(TakenBack { place, written });
    }
}

/// A save after an edit of it was taken back.
#[derive(Debug)]
pub struct TakenBack
{
    pub place: SavePlace,
    pub written: WrittenSave,
}

pub(crate) fn is_taking_back(reason: &str) -> bool
{
    return reason.starts_with(TAKEN_BACK);
}

/// Read the save at `place` and the edit that made it.
pub fn last_edit(place: &SavePlace) -> Result<(Vec<u8>, Option<WrittenEdit>), AppError>
{
    let bytes = place.read()?;
    let edit = WrittenEdit::of(place, &bytes)?;
    return Ok((bytes, edit));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::fs;
    use crate::workspace::save_sets::{file_mtime_nanos, set_file_mtime_nanos};

    const SAVED_AT: u64 = 1_700_000_000_000_000_000;

    /// Write `edited` over the save, as the editor does.
    fn edit(path: &Path, destination: &str, edited: &[u8], reason: &str) -> SavePlace
    {
        let bytes = fs::read(path).expect("read the save");
        let destination = path.with_file_name(destination);
        OpenedSave::file(path, &bytes).replace(&destination, edited, None, reason).expect("edit");
        return SavePlace::File(destination);
    }

    fn step_back(place: &SavePlace) -> SavePlace
    {
        let (bytes, edit) = last_edit(place).expect("read the edit");
        return edit.expect("an edit").take_back(place, &bytes, None).expect("take it back").place;
    }

    #[test]
    fn edits_are_taken_back_one_by_one()
    {
        let root = crate::test_support::test_fixture_root("take-edits-back");
        let save = root.join("GTASAsf1.b");
        fs::write(&save, b"played").expect("the game saves");
        set_file_mtime_nanos(&save, SAVED_AT).expect("date the save");
        let place = SavePlace::File(save.clone());
        assert_eq!(last_edit(&place).expect("read").1, None, "the game wrote it");

        edit(&save, "GTASAsf1.b", b"rich", "edited: cash");
        let (_, first) = last_edit(&place).expect("read");
        let first = first.expect("an edit");
        assert_eq!(first.what(), "cash");
        assert_eq!(first.before.file_name(), "GTASAsf1.b", "a save is told by its name");
        assert_eq!(first.before.as_file().and_then(file_mtime_nanos), Some(SAVED_AT), "the copy has the time of the save");
        edit(&save, "GTASAsf1.b", b"rich and healthy", "edited: health");

        assert_eq!(step_back(&place), place);
        assert_eq!(fs::read(&save).expect("read"), b"rich");
        assert_eq!(step_back(&place), place);
        assert_eq!(fs::read(&save).expect("read"), b"played", "not the edit that was just taken back");
        assert_eq!(last_edit(&place).expect("read").1, None);

        edit(&save, "GTASAsf1.b", b"rich", "edited: cash");
        fs::write(&save, b"played on").expect("the game saves over the edit");
        assert_eq!(last_edit(&place).expect("read").1, None);
        fs::remove_dir_all(&root).expect("remove the fixture");
    }

    #[test]
    fn a_save_that_got_another_name_has_its_old_one_again()
    {
        let root = crate::test_support::test_fixture_root("take-a-name-back");
        let save = root.join("_36.bbsave");
        fs::write(&save, b"played").expect("the game saves");
        let renamed = edit(&save, "_100.bbsave", b"all done", "edited: percent");
        assert!(!save.exists());
        let kept = last_edit(&renamed).expect("read").1.expect("an edit").before;
        assert_eq!(step_back(&renamed), SavePlace::File(save.clone()));
        assert_eq!(fs::read(&save).expect("read"), b"played");
        assert_eq!(fs::read_dir(&root).expect("list").count(), 2, "the save, and the folder of the copies");

        // A copy that was changed is not put back.
        let place = edit(&save, "_36.bbsave", b"again", "edited: again");
        let (bytes, edit) = last_edit(&place).expect("read");
        let edit = edit.expect("an edit");
        let copy = edit.before.as_file().expect("a file").to_path_buf();
        assert_ne!(SavePlace::File(copy.clone()), kept);
        fs::write(&copy, b"damaged").expect("damage the copy");
        assert!(edit.take_back(&place, &bytes, None).is_err());
        assert_eq!(fs::read(&save).expect("read"), b"again");
        fs::remove_dir_all(&root).expect("remove the fixture");
    }
}
