//! Tests of snapshot retention: pruning order, foreign directories and other profiles' snapshots.

use crate::prelude::FixtureValue;
use crate::reporting::local_day;
use crate::workspace::saves_reconstruction::{SnapshotOrigin, list_save_snapshots, newest_saves_in_snapshots, restore_save_snapshot};
use super::super::snapshot::write_snapshot_manifest;
use super::*;

#[test]
fn snapshots_are_copied_and_pruned_to_retention()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-snap-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    let backup_root = root.join("backups");
    fs::create_dir_all(&save_root).expect("the test fixture is created before this assertion reads it");
    fs::write(save_root.join("GTASAsf1.b"), b"slot one")
        .expect("the test fixture is created before this assertion reads it");
    let policy = ResolvedSavePolicy {
        adapter: None,
        package_saves: Some(gta_sa_save_spec()),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(save_root.clone()),
        backup_dir: backup_root.clone(),
        retention: 1,
    };

    let first = snapshot_saves(&root, "default", &policy, "test")
        .expect("snapshot the fixture")
        .expect("a snapshot is expected");
    assert_eq!(first.files.len(), 1);
    assert!(PathBuf::from(&first.directory).join("snapshot.json").exists());
    std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS)); // flakiness: allow: the sleep makes the snapshot's modification time differ; the assertion reads that timestamp
    let second = snapshot_saves(&root, "default", &policy, "test")
        .expect("snapshot again")
        .expect("a snapshot is expected");
    assert_ne!(first.id, second.id);
    assert!(!PathBuf::from(&first.directory).exists(), "retention keeps the newest");
    assert!(PathBuf::from(&second.directory).exists());
    let listed = list_save_snapshots(&backup_root, Some(&save_root));
    assert_eq!(listed.len(), 1, "retention leaves one snapshot to list");
    assert_eq!(listed.first().expect("one listed snapshot").id, second.id);
    let held = newest_saves_in_snapshots(&root, &policy).expect("what the snapshots hold");
    let newest = held.get(&second.id).expect("a snapshot has a newest save");
    assert_eq!(newest.name, "GTASAsf1.b");
    assert!(PathBuf::from(&newest.path).starts_with(&second.directory), "it is read from the snapshot");

    fs::remove_dir_all(&root).expect("remove the test fixture");
}

/// Fixture paths handed back by `snapshot_fixture`.
pub(super) struct SnapshotFixture
{
    pub(super) root: PathBuf,
    pub(super) saves: PathBuf,
    pub(super) policy: ResolvedSavePolicy,
}

pub(super) fn snapshot_fixture(name: &str, retention: usize) -> SnapshotFixture
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-prune-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let saves = root.join("saves");
    fs::create_dir_all(&saves).fixture("create fixture");
    fs::write(saves.join("GTASAsf1.b"), b"one").fixture("write save");
    let policy = ResolvedSavePolicy {
        adapter: None,
        package_saves: Some(gta_sa_save_spec()),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(saves.clone()),
        backup_dir: root.join("backups"),
        retention,
    };
    return SnapshotFixture { root, saves, policy };
}

#[test]
fn pruning_never_removes_a_directory_that_is_not_a_snapshot()
{
    // The backup directory is user-configurable (config, environment,
    // --save-backup-dir, a profile policy); it can hold the user's own
    // folders, which carry no snapshot manifest.
    let SnapshotFixture { root, saves: _saves, policy } = snapshot_fixture("foreign", 1);
    let own = policy.backup_dir.join("my-manual-backups");
    fs::create_dir_all(&own).fixture("create user folder");
    fs::write(own.join("GTASAsf1.b"), b"hand copied").fixture("write user file");

    snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");
    snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");

    assert_eq!(
        fs::read(own.join("GTASAsf1.b")).fixture("the user's folder survives pruning"),
        b"hand copied"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn one_profiles_retention_does_not_prune_another_profiles_snapshots()
{
    let SnapshotFixture { root, saves: _saves, policy } = snapshot_fixture("profiles", 1);
    let other = snapshot_saves(&root, "other", &policy, "test")
        .fixture("snapshot")
        .fixture("a snapshot");
    std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS)); // flakiness: allow: the sleep makes the snapshot's modification time differ; the assertion reads that timestamp
    snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");
    snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");

    assert!(
        PathBuf::from(&other.directory).join("snapshot.json").is_file(),
        "profile `p` keeping one snapshot must not delete profile `other`'s only snapshot"
    );
    let own: Vec<_> = list_save_snapshots(&policy.backup_dir, None)
        .into_iter()
        .filter(|snapshot| snapshot.profile == "p")
        .collect();
    assert_eq!(own.len(), 1, "profile `p` is still pruned to its retention");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn restoring_the_oldest_snapshot_at_full_retention_restores_it()
{
    let SnapshotFixture { root, saves, policy } = snapshot_fixture("restore-oldest", SAMPLE_COUNT);
    let oldest = snapshot_saves(&root, "p", &policy, "test")
        .fixture("snapshot")
        .fixture("a snapshot");
    std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS)); // flakiness: allow: the sleep makes the snapshot's modification time differ; the assertion reads that timestamp
    fs::write(saves.join("GTASAsf1.b"), b"two").fixture("write save");
    snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");
    fs::write(saves.join("GTASAsf1.b"), b"live").fixture("write save");

    // The pre-restore safety snapshot takes retention past its limit; the
    // snapshot being restored must not be the one pruned to make room.
    let restored = restore_save_snapshot(&root, &policy, &oldest.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
        .fixture("restore the oldest snapshot");
    assert_eq!(restored.restored, 1, "the snapshot's file is restored");
    assert_eq!(
        fs::read(saves.join("GTASAsf1.b")).fixture("read restored save"),
        b"one"
    );
    assert!(
        PathBuf::from(&oldest.directory).join("snapshot.json").is_file(),
        "the snapshot the user restored from still exists"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// A snapshot of profile `p` without files; its id ends in `sequence`.
fn write_empty_snapshot(backups: &Path, created_unix: u64, sequence: &str)
{
    let id = format!("save-p-{created_unix}-42-{sequence}");
    let directory = backups.join(&id);
    fs::create_dir_all(&directory).fixture("create fixture");
    write_snapshot_manifest(&SaveSnapshot {
        saves_of: None,
        version: 1,
        id,
        created_unix,
        profile: "p".to_string(),
        reason: "launch".to_string(),
        directory: directory.display().to_string(),
        files: Vec::new(),
        total_bytes: 0,
        save_root: None,
    })
    .fixture("write manifest");
}

#[test]
fn of_the_days_before_the_retention_the_last_snapshot_stays()
{
    const HOUR: u64 = 3_600;
    const SOME_DAY: u64 = 20_000 * 24 * HOUR;
    // The days are those of the player, wherever this runs.
    let midnight = (1..=96u64)
        .map(|quarter| return SOME_DAY.saturating_add(quarter.saturating_mul(HOUR / 4)))
        .find(|time| return local_day(*time) != local_day(time.saturating_sub(HOUR / 4)))
        .fixture("a day begins within a day");
    let root = crate::test_support::test_fixture_root("save-prune-days");
    let backups = root.join("backups");
    // Three on each of forty days.
    let taken: Vec<(u64, u64)> = (0..40u64).flat_map(|day| return [2u64, 12, 21].map(|hour| return (day, hour))).collect();
    let at = |(day, hour): (u64, u64)| {
        return midnight.saturating_add(day.saturating_mul(24).saturating_add(hour).saturating_mul(HOUR));
    };
    for snapshot in &taken
    {
        write_empty_snapshot(&backups, at(*snapshot), "0");
    }
    let scope = SnapshotScope { backup_dir: &backups, profile: "p", save_root: None };
    prune_snapshots(&scope, 4, None).fixture("prune");

    let kept: Vec<(u64, u64)> = taken
        .into_iter()
        .filter(|snapshot| return backups.join(format!("save-p-{}-42-0", at(*snapshot))).is_dir())
        .collect();
    // The newest four are all of the last day and the last of the day before;
    // thirty days before that have their last one.
    let mut expected: Vec<(u64, u64)> = (8..38u64).map(|day| return (day, 21)).collect();
    expected.extend([(38, 21), (39, 2), (39, 12), (39, 21)]);
    assert_eq!(kept, expected);
    prune_snapshots(&scope, 4, None).fixture("prune again");
    assert_eq!(fs::read_dir(&backups).fixture("list").count(), expected.len(), "nothing more goes");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn retention_keeps_the_later_of_two_snapshots_from_one_second()
{
    // Snapshot ids end in a per-process sequence. A same-second tie was
    // broken by comparing ids as text, where `-10` sorts before `-9`, so
    // retention removed the newer snapshot and kept the older.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-prune-order-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let backups = root.join("backups");
    for sequence in retention_keeps_the_later_of_two_snapshots_from_one_second_cases()
    {
        // literal: allow: the fixture value is the specimen under judgment
        write_empty_snapshot(&backups, 1_700_000_000, sequence);
    }

    let scope = SnapshotScope { backup_dir: &backups, profile: "p", save_root: None };
    prune_snapshots(&scope, 1, None).fixture("prune");

    assert!(backups.join("save-p-1700000000-42-10").is_dir(), "the later snapshot is kept");
    assert!(!backups.join("save-p-1700000000-42-9").exists(), "the earlier one is removed");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `retention_keeps_the_later_of_two_snapshots_from_one_second`, declared apart from the logic that reads them.
pub(super) fn retention_keeps_the_later_of_two_snapshots_from_one_second_cases() -> Vec<&'static str>
{
    return vec!["9", "10"];
}
