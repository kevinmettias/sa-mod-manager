//! Tests of reusing an unchanged automatic snapshot, and when a fresh one must be taken instead.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn an_unchanged_automatic_snapshot_is_reused()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-reuse-{}-{}",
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
        retention: SAMPLE_DEFAULT_RETENTION,
    };
    let first = snapshot_saves(&root, "p", &policy, "launch")
        .fixture("snapshot")
        .fixture("a snapshot");
    let second = snapshot_saves(&root, "p", &policy, "launch")
        .fixture("snapshot")
        .fixture("a snapshot");
    assert_eq!(
        first.id, second.id,
        "unchanged saves reuse the latest automatic snapshot"
    );
    let directories = fs::read_dir(&policy.backup_dir)
        .fixture("read backups")
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .count();
    assert_eq!(directories, 1, "no duplicate snapshot directory is created");
    fs::write(saves.join("GTASAsf1.b"), b"two").fixture("write save");
    let third = snapshot_saves(&root, "p", &policy, "prepare-run")
        .fixture("snapshot")
        .fixture("a snapshot");
    assert_ne!(third.id, first.id, "changed saves take a new snapshot");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_launch_after_saves_return_to_an_older_state_takes_a_fresh_snapshot()
{
    // A launch skips its snapshot when the saves are unchanged since the
    // latest one. Any older snapshot with the same saves was reused, so
    // after the saves went back to an earlier state (a restore) the
    // backup of what this session starts from was the oldest snapshot,
    // the first retention removes.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-reuse-latest-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let saves = root.join("saves");
    fs::create_dir_all(&saves).fixture("create fixture");
    let policy = ResolvedSavePolicy {
        adapter: None,
        package_saves: Some(gta_sa_save_spec()),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(saves.clone()),
        backup_dir: root.join("backups"),
        // literal: allow: the fixture value is the specimen under judgment
        retention: 2,
    };
    fs::write(saves.join("GTASAsf1.b"), b"one").fixture("write save");
    let first = snapshot_saves(&root, "p", &policy, "launch")
        .fixture("snapshot")
        .fixture("a snapshot");
    fs::write(saves.join("GTASAsf1.b"), b"two").fixture("write save");
    snapshot_saves(&root, "p", &policy, "launch").fixture("snapshot");
    fs::write(saves.join("GTASAsf1.b"), b"one").fixture("the saves go back");

    let third = snapshot_saves(&root, "p", &policy, "launch")
        .fixture("snapshot")
        .fixture("a snapshot");

    assert_ne!(third.id, first.id, "the latest snapshot holds other saves, so a new one is taken");
    assert!(
        Path::new(&third.directory).join("GTASAsf1.b").is_file(),
        "the saves this session starts from are kept by retention"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The two save folders the fixture shares between games.
pub(super) const SAMPLE_SAVE_FOLDERS: [&str; 2] = ["other-game-saves", "saves"];

#[test]
fn a_snapshot_of_another_save_folder_is_neither_reused_nor_pruned()
{
    // A backup folder set in the settings is shared by every game, and
    // every game has a `default` profile. Snapshots were matched by
    // profile name alone: a launch reused another game's snapshot as its
    // own backup, and retention removed another game's save backups.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-shared-backups-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let backups = root.join("backups");
    let policy_for = |saves: &Path| {
        return ResolvedSavePolicy {
            adapter: None,
        package_saves: Some(gta_sa_save_spec()),
            mode: SaveBackupMode::Snapshot,
            save_root: SaveRootLookup::Found(saves.to_path_buf()),
            backup_dir: backups.clone(),
            retention: 1,
        };
    };
    let other_saves = root.join("other-game-saves");
    let saves = root.join("saves");
    for name in SAMPLE_SAVE_FOLDERS
    {
        let folder = root.join(name);
        fs::create_dir_all(&folder).fixture("create fixture");
        fs::write(folder.join("GTASAsf1.b"), b"slot one").fixture("write save");
    }
    let other = snapshot_saves(&root.join("other-game"), "default", &policy_for(&other_saves), "launch")
        .fixture("snapshot")
        .fixture("the other game's snapshot");

    let first = snapshot_saves(&root.join("game"), "default", &policy_for(&saves), "launch")
        .fixture("snapshot")
        .fixture("this game's snapshot");
    fs::write(saves.join("GTASAsf1.b"), b"slot one, later").fixture("write save");
    snapshot_saves(&root.join("game"), "default", &policy_for(&saves), "launch").fixture("snapshot");

    assert_ne!(first.id, other.id, "another game's snapshot is not this game's backup");
    assert!(
        Path::new(&other.directory).join("GTASAsf1.b").is_file(),
        "this game's retention leaves another game's backup alone"
    );
    assert!(!Path::new(&first.directory).exists(), "this game's own retention still applies");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
