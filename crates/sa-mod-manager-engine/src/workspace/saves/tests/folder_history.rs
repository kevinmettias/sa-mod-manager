//! The history of a profile without a save set: the saves in the save folder
//! and in the backups of it.

use crate::prelude::FixtureValue;
use crate::workspace::save_sets::set_file_mtime_nanos;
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
fn a_folder_without_a_backup_has_the_saves_that_are_there()
{
    let folder = SaveFolder::new("folder-history-no-backup");
    let only = folder.play("GTASAsf3.b", "only", 10);
    let history = folder.history().fixture("there is a save");
    assert_eq!(history.source, HistorySource::Folder { backups: 0 });
    assert_eq!(history.saves().iter().map(|kept| return kept.place.clone()).collect::<Vec<_>>(), [SavePlace::File(only)]);
    fs::remove_dir_all(&folder.root).fixture("remove the fixture");
}
