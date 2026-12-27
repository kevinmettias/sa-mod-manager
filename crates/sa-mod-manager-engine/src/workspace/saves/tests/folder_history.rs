//! The history of a profile without a save set: the saves in the save folder
//! and in the backups of it.

use crate::prelude::FixtureValue;
use crate::workspace::save_sets::set_file_mtime_nanos;
use crate::workspace::saves_reconstruction::{SnapshotOrigin, restore_save_snapshot};
use super::super::save_history::{HistorySource, SaveHistory};
use super::*;

const NANOS: u64 = 1_000_000_000;

struct SaveFolder
{
    root: PathBuf,
    saves: PathBuf,
    policy: ResolvedSavePolicy,
}

impl SaveFolder
{
    fn new(name: &str) -> Self
    {
        let root = crate::test_support::test_fixture_root(name);
        let saves = root.join("saves");
        fs::create_dir_all(&saves).fixture("create the save folder");
        let policy = ResolvedSavePolicy {
            adapter: None,
            package_saves: Some(gta_sa_save_spec()),
            mode: SaveBackupMode::Snapshot,
            save_root: SaveRootLookup::Found(saves.clone()),
            backup_dir: root.join("backups"),
            retention: SAMPLE_DEFAULT_RETENTION,
        };
        return Self { root, saves, policy };
    }

    /// The game saves `content` at this second.
    fn play(&self, slot: &str, content: &str, second: u64) -> PathBuf
    {
        let path = self.saves.join(slot);
        fs::write(&path, content).fixture("write the save");
        set_file_mtime_nanos(&path, second.saturating_mul(NANOS)).fixture("date the save");
        return path;
    }

    fn back_up(&self) -> PathBuf
    {
        let backup = snapshot_saves(&self.root, "played", &self.policy, "test").fixture("back up").fixture("a backup");
        return PathBuf::from(backup.directory);
    }

    fn history(&self) -> Option<SaveHistory>
    {
        return SaveHistory::of_folder(&self.root, &self.policy).fixture("read the history");
    }
}

#[test]
fn the_backups_tell_the_saves_the_game_wrote_over()
{
    let folder = SaveFolder::new("folder-history");
    assert!(folder.history().is_none(), "nothing was saved yet");
    fs::write(folder.saves.join("gta_sa.set"), b"settings").fixture("write the settings");
    let first = folder.play("GTASAsf1.b", "first", 10);
    let first_backup = folder.back_up();
    folder.play("GTASAsf1.b", "second", 20);
    let other = folder.play("GTASAsf2.b", "other slot", 30);
    let second_backup = folder.back_up();
    let live = folder.play("GTASAsf1.b", "third", 40);
    assert_eq!(first, live, "the game has one file for a slot");

    let history = folder.history().fixture("there are saves");
    assert_eq!(history.source, HistorySource::Folder { backups: 2 });
    let saves: Vec<(&SavePlace, u64)> =
        history.saves().iter().map(|kept| return (&kept.place, kept.written_unix)).collect();
    let places = [
        first_backup.join("GTASAsf1.b"),
        second_backup.join("GTASAsf1.b"),
        second_backup.join("GTASAsf2.b"),
        live.clone(),
    ]
    .map(SavePlace::File);
    let expected: Vec<(&SavePlace, u64)> = places.iter().zip([10, 20, 30, 40]).collect();
    assert_eq!(saves, expected, "each content once, at the oldest place that has it, and no settings");

    // The save of the other slot is the one in the backup.
    let other = SavePlace::File(other);
    assert_eq!(history.kept_at(&other).map(|kept| return &kept.place), places.get(2));
    assert!(history.comes_after(&SavePlace::File(live), &other));
    assert!(history.content_of(&SavePlace::File(folder.root.join("GTASAsf1.b"))).is_none(), "that one is from elsewhere");
    fs::remove_dir_all(&folder.root).fixture("remove the fixture");
}

#[test]
fn an_edited_save_is_marked_and_the_one_before_it_is_told_too()
{
    let folder = SaveFolder::new("folder-history-edited");
    let save = folder.play("GTASAsf1.b", "played", 10);
    let opened = crate::workspace::save_write::OpenedSave::file(&save, b"played");
    opened.replace(&save, b"edited", None, "edited: cash").fixture("edit the save");

    let history = folder.history().fixture("there are saves");
    assert_eq!(history.source, HistorySource::Folder { backups: 1 }, "the copy the editor keeps");
    let told: Vec<(String, bool)> =
        history.saves().iter().map(|kept| return (kept.place.file_name(), kept.is_edited)).collect();
    assert_eq!(told, [("GTASAsf1.b".to_string(), false), ("GTASAsf1.b".to_string(), true)]);
    assert_eq!(history.saves().first().map(|kept| return kept.written_unix), Some(10), "the time the game saved at");

    // Taken back, the save is the game's own again.
    let opened = crate::workspace::save_write::OpenedSave::file(&save, b"edited");
    opened.replace(&save, b"played", None, "taken back: edited: cash").fixture("take it back");
    let history = folder.history().fixture("there are saves");
    let live = history.kept_at(&SavePlace::File(save)).fixture("the live save");
    assert!(!live.is_edited);
    let taken_back: Vec<bool> = history.saves().iter().map(|kept| return kept.is_taken_back).collect();
    assert_eq!(taken_back, [false, true], "the edit is there to look at, and no step on the way");
    fs::remove_dir_all(&folder.root).fixture("remove the fixture");
}

#[test]
fn a_copy_that_an_edit_made_is_no_save_of_the_game()
{
    let folder = SaveFolder::new("folder-history-copy");
    let save = folder.play("GTASAsf1.b", "played", 10);
    let copy = folder.saves.join("GTASAsf2.b");
    let elsewhere = folder.root.join("kept");
    let opened = crate::workspace::save_write::OpenedSave::file(&save, b"played");
    opened.write_derived(&copy, b"rich", "edited: cash").fixture("write a copy");
    let history = folder.history().fixture("there are saves");
    assert_eq!(history.source, HistorySource::Folder { backups: 0 }, "nothing was replaced");
    assert_eq!(history.kept_at(&SavePlace::File(copy)).map(|kept| return kept.is_edited), Some(true));

    opened.replace(&save, b"healthy", Some(&elsewhere), "edited: health").fixture("keep the save elsewhere");
    let history = folder.history().fixture("there are saves");
    let names: Vec<(String, bool)> = history
        .saves()
        .iter()
        .map(|kept| return (fs::read_to_string(&kept.content).fixture("read the content"), kept.is_edited))
        .collect();
    assert_eq!(names.first(), Some(&("played".to_string(), false)), "the save the edit replaced is still told");
    assert_eq!(names.iter().filter(|(_, is_edited)| return *is_edited).count(), 2);
    fs::remove_dir_all(&folder.root).fixture("remove the fixture");
}

#[test]
fn a_restored_backup_leaves_what_came_after_it_behind()
{
    let folder = SaveFolder::new("folder-history-restored");
    folder.play("GTASAsf1.b", "first", 10);
    let backup = folder.back_up();
    let id = backup.file_name().map(|name| return name.to_string_lossy().into_owned()).fixture("the backup has a name");
    folder.play("GTASAsf1.b", "second", 20);
    restore_save_snapshot(&folder.root, &folder.policy, &id, ForceMode::Forced, SnapshotOrigin::CurrentFolder).fixture("put the backup back");
    let history = folder.history().fixture("there are saves");
    let restored = history.went_back();
    assert_eq!(restored.len(), 1, "{restored:?}");
    fs::remove_dir_all(&folder.root).fixture("remove the fixture");
}

#[test]
fn a_folder_without_a_backup_has_the_saves_that_are_there()
{
    let folder = SaveFolder::new("folder-history-no-backup");
    let only = folder.play("GTASAsf3.b", "only", 10);
    let history = folder.history().fixture("there is a save");
    assert_eq!(history.source, HistorySource::Folder { backups: 0 });
    assert_eq!(history.saves().iter().map(|kept| return kept.place.clone()).collect::<Vec<_>>(), [SavePlace::File(only)]);

    folder.play("GTASAsf3.b", "later", 20);
    let later = folder.history().fixture("there is a save");
    let [before, now] = [&history, &later].map(|history| return history.saves().first().fixture("the save"));
    assert_eq!(before.content, now.content, "the game wrote over the file");
    assert_ne!(before.identity, now.identity, "what was read of it before is of another save");
    fs::remove_dir_all(&folder.root).fixture("remove the fixture");
}
