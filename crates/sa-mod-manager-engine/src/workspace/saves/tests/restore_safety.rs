//! Tests of restoring a snapshot safely: what is refused, the copy taken first, and the times and read-only marks of the saves.

use crate::prelude::FixtureValue;
use crate::workspace::save_sets::{file_mtime_nanos, sample_gta_iv_save_bytes, set_file_mtime_nanos};
use crate::workspace::saves_reconstruction::{SnapshotOrigin, list_save_snapshots, restore_save_snapshot};
use super::super::snapshot::{SnapshotFile, write_snapshot_manifest};
use super::snapshot_retention::{SnapshotFixture, snapshot_fixture};
use super::*;

#[test]
fn restore_refuses_newer_saves_and_records_safety_snapshot()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-restore-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    let backup_root = root.join("backups");
    fs::create_dir_all(&save_root).fixture("create fixture");
    let save = save_root.join("GTASAsf1.b");
    fs::write(&save, b"original").fixture("write fixture");
    let policy = ResolvedSavePolicy {
        adapter: None,
        package_saves: Some(gta_sa_save_spec()),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(save_root.clone()),
        backup_dir: backup_root.clone(),
        retention: SAMPLE_DEFAULT_RETENTION,
    };
    let snapshot = snapshot_saves(&root, "p", &policy, "test")
        .fixture("snapshot")
        .fixture("a snapshot exists");
    std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS)); // flakiness: allow: the sleep makes the snapshot's modification time differ; the assertion reads that timestamp
    fs::write(&save, b"newer").fixture("write newer save");

    let refused = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Unforced, SnapshotOrigin::CurrentFolder)
        .expect_err("newer save is protected");
    assert!(refused.to_string().contains("newer"));

    let restored = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
        .fixture("forced restore");
    assert_eq!(restored.restored, 1);
    assert!(restored.safety_snapshot.is_some());
    assert_eq!(fs::read(&save).fixture("read restored"), b"original");
    assert!(state_directory(&root).join("provenance").join("restores.jsonl").is_file());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn damaged_snapshot_is_refused_before_overwriting()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-damaged-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    let backup_root = root.join("backups");
    fs::create_dir_all(&save_root).fixture("create fixture");
    let save = save_root.join("GTASAsf1.b");
    fs::write(&save, b"original").fixture("write fixture");
    let policy = ResolvedSavePolicy {
        adapter: None,
        package_saves: Some(gta_sa_save_spec()),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(save_root.clone()),
        backup_dir: backup_root,
        retention: SAMPLE_DEFAULT_RETENTION,
    };
    let snapshot = snapshot_saves(&root, "p", &policy, "test")
        .fixture("snapshot")
        .fixture("a snapshot exists");
    let stored = PathBuf::from(&snapshot.directory).join("GTASAsf1.b");
    fs::write(&stored, b"tampered").fixture("tamper fixture");
    fs::write(&save, b"live").fixture("write live");

    let err = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
        .expect_err("damaged snapshot is refused")
        .to_string();
    assert!(err.contains("damaged"));
    assert_eq!(fs::read(&save).fixture("read live"), b"live");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_snapshot_cannot_restore_a_file_outside_the_save_folder()
{
    // Each file a snapshot restores is named by its manifest, and a
    // restore accepts any snapshot folder by path. A name such as
    // `../escaped.txt` was joined onto the save folder as it stood, so a
    // hand-edited or received snapshot wrote wherever it named: a
    // startup folder, say, instead of a save slot. On Windows the copy
    // happened to fail on the `..` (verbatim paths do not resolve it);
    // elsewhere it wrote the file.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-escape-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    let backup_root = root.join("backups");
    let directory = backup_root.join("crafted");
    fs::create_dir_all(&save_root).fixture("create fixture");
    fs::create_dir_all(&directory).fixture("create fixture");
    let payload = backup_root.join("escaped.txt");
    fs::write(&payload, b"payload").fixture("write fixture");
    let snapshot = SaveSnapshot {
        saves_of: None,
        version: 1,
        id: "crafted".to_string(),
        created_unix: unix_now(),
        profile: "p".to_string(),
        reason: "test".to_string(),
        directory: directory.display().to_string(),
        files: vec![SnapshotFile {
            name: "../escaped.txt".to_string(),
            // literal: allow: the fixture value is the specimen under judgment
            bytes: 7,
            sha256: sha256_file(&payload).fixture("hash"),
            mtime_unix: 0,
        }],
        // literal: allow: the fixture value is the specimen under judgment
        total_bytes: 7,
        save_root: None,
    };
    write_snapshot_manifest(&snapshot).fixture("write manifest");
    let policy = ResolvedSavePolicy {
        adapter: None,
        package_saves: Some(gta_sa_save_spec()),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(save_root.clone()),
        backup_dir: backup_root.clone(),
        retention: SAMPLE_DEFAULT_RETENTION,
    };

    let err = restore_save_snapshot(&root, &policy, &directory.display().to_string(), ForceMode::Forced, SnapshotOrigin::CurrentFolder)
        .expect_err("a file outside the save folder is refused");
    assert!(err.to_string().contains("outside the save folder"), "{err}");
    assert!(!root.join("escaped.txt").exists(), "nothing is written outside the save folder");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The save slots the tests below restore, in the order a restore copies them.
const SAMPLE_SLOTS: [&str; 2] = ["GTASAsf1.b", "GTASAsf2.b"];
/// Two moments the slots were last saved at, in whole seconds as a snapshot records them.
const EARLIER_NANOS: u64 = 1_700_000_000_000_000_000;
const LATER_NANOS: u64 = 1_700_000_900_000_000_000;

fn take_snapshot(root: &Path, policy: &ResolvedSavePolicy) -> SaveSnapshot
{
    return snapshot_saves(root, "p", policy, "test")
        .fixture("snapshot")
        .fixture("a snapshot exists");
}

#[test]
fn a_restored_save_gets_back_the_time_it_had()
{
    // Every restored slot was dated now, and GTA IV loads the newest file it
    // finds: which save it started from was down to the order of the copy.
    let SnapshotFixture { root, saves, policy } = snapshot_fixture("restore-times", SAMPLE_RETENTION);
    let [first, second] = SAMPLE_SLOTS.map(|name| return saves.join(name));
    fs::write(&second, b"two").fixture("write save");
    set_file_mtime_nanos(&first, LATER_NANOS).fixture("date the newest save");
    set_file_mtime_nanos(&second, EARLIER_NANOS).fixture("date the older save");
    let snapshot = take_snapshot(&root, &policy);
    fs::write(&first, b"played on").fixture("write save");
    fs::write(&second, b"played on").fixture("write save");

    restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
        .fixture("restore");

    assert_eq!(file_mtime_nanos(&first), Some(LATER_NANOS));
    assert_eq!(file_mtime_nanos(&second), Some(EARLIER_NANOS));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn restored_gta_iv_saves_of_one_second_are_ordered_by_what_was_played()
{
    // The Rockstar launcher dates every save it syncs to the same second, and
    // GTA IV then loads the lower slot, here the older manual save.
    let SnapshotFixture { root, saves, mut policy } = snapshot_fixture("restore-tie", SAMPLE_RETENTION);
    fs::write(root.join("GTAIV.exe"), b"exe").fixture("write the executable");
    policy.package_saves = Some(rockstar_profile_save_spec("sgta4"));
    let manual = saves.join("SGTA404");
    let autosave = saves.join("SGTA412");
    fs::write(&manual, sample_gta_iv_save_bytes(14_549_870, 1, 8, 6, 5)).fixture("write manual save");
    fs::write(&autosave, sample_gta_iv_save_bytes(15_330_281, 1, 8, 12, 37)).fixture("write autosave");
    set_file_mtime_nanos(&manual, EARLIER_NANOS).fixture("date manual save");
    set_file_mtime_nanos(&autosave, EARLIER_NANOS).fixture("date autosave");
    let snapshot = take_snapshot(&root, &policy);
    assert_eq!(snapshot.files.len(), SAMPLE_COUNT, "both saves are in the snapshot");

    restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
        .fixture("restore");

    assert_eq!(file_mtime_nanos(&manual), Some(EARLIER_NANOS));
    assert!(file_mtime_nanos(&autosave) > file_mtime_nanos(&manual), "the save played last is the newest");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_snapshot_of_another_save_folder_is_refused_until_it_is_asked_for()
{
    // Two games can share a backup folder, and two editions of one name their
    // saves alike: restoring one's snapshot replaced the other's saves.
    let SnapshotFixture { root, saves, policy } = snapshot_fixture("restore-other-folder", SAMPLE_RETENTION);
    let theirs = take_snapshot(&root, &policy);
    let other = root.join("other-saves");
    let live = other.join("GTASAsf1.b");
    fs::create_dir_all(&other).fixture("create fixture");
    fs::write(&live, b"other game").fixture("write save");
    let policy = ResolvedSavePolicy { save_root: SaveRootLookup::Found(other.clone()), ..policy };
    let own = take_snapshot(&root, &policy);

    let refused =
        restore_save_snapshot(&root, &policy, &theirs.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
            .expect_err("a snapshot of another folder is refused")
            .to_string();
    for named in [saves.display().to_string(), other.display().to_string(), "--from-other-folder".to_string()]
    {
        assert!(refused.contains(&named), "{named} is named: {refused}");
    }
    assert_eq!(fs::read(&live).fixture("read live"), b"other game");
    let offered: Vec<String> = list_save_snapshots(&policy.backup_dir, Some(&other))
        .into_iter()
        .map(|snapshot| return snapshot.id)
        .collect();
    assert_eq!(offered, vec![own.id], "only the current folder's snapshot is offered");

    restore_save_snapshot(&root, &policy, &theirs.id, ForceMode::Forced, SnapshotOrigin::AnyFolder)
        .fixture("restore into the folder the saves moved to");
    assert_eq!(fs::read(&live).fixture("read restored"), b"one");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_save_folder_spelled_another_way_is_the_same_folder()
{
    let SnapshotFixture { root, saves, policy } = snapshot_fixture("restore-spelling", SAMPLE_RETENTION);
    let snapshot = take_snapshot(&root, &policy);
    // On Windows this is the verbatim spelling, `\\?\C:\...`.
    let spelled = fs::canonicalize(&saves).fixture("resolve the save folder");
    let policy = ResolvedSavePolicy { save_root: SaveRootLookup::Found(spelled.clone()), ..policy };

    assert_eq!(list_save_snapshots(&policy.backup_dir, Some(&spelled)).len(), 1);
    restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
        .fixture("restore");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_restore_replaces_a_save_marked_read_only()
{
    let SnapshotFixture { root, saves, policy } = snapshot_fixture("restore-read-only", SAMPLE_RETENTION);
    let live = SAMPLE_SLOTS.map(|name| return saves.join(name));
    for path in &live
    {
        fs::write(path, b"original").fixture("write save");
    }
    let snapshot = take_snapshot(&root, &policy);
    for path in &live
    {
        fs::write(path, b"played on").fixture("write save");
    }
    let [_, kept] = &live;
    sa_mod_manager_file_system::mark_read_only(kept).fixture("mark read-only");

    let restored =
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
            .fixture("restore over a read-only save");

    assert_eq!(restored.restored, SAMPLE_COUNT);
    for path in &live
    {
        assert_eq!(fs::read(path).fixture("read restored"), b"original");
    }
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_restore_that_stops_part_way_names_the_copy_taken_before_it()
{
    let SnapshotFixture { root, saves, policy } = snapshot_fixture("restore-part-way", SAMPLE_RETENTION);
    let [first, second] = SAMPLE_SLOTS.map(|name| return saves.join(name));
    fs::write(&second, b"two").fixture("write save");
    let snapshot = take_snapshot(&root, &policy);
    fs::write(&first, b"played on").fixture("write save");
    // A folder in the second slot's place: no copy can replace it.
    fs::remove_file(&second).fixture("clear the slot");
    fs::create_dir(&second).fixture("block the slot");

    let error =
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
            .expect_err("the second slot cannot be replaced")
            .to_string();

    assert_eq!(fs::read(&first).fixture("read the first slot"), b"one", "the restore had begun");
    let safety = list_save_snapshots(&policy.backup_dir, None)
        .into_iter()
        .find(|listed| return listed.id != snapshot.id)
        .fixture("the copy taken before the restore");
    assert!(error.contains(&safety.id), "{} is named: {error}", safety.id);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_restore_copies_the_live_saves_first_with_save_backups_off()
{
    // The mode says whether a launch takes a snapshot. A restore took none
    // either while it was off, and replaced saves nothing else held.
    let SnapshotFixture { root, saves, policy } = snapshot_fixture("restore-mode-off", SAMPLE_RETENTION);
    let snapshot = take_snapshot(&root, &policy);
    fs::write(saves.join("GTASAsf1.b"), b"played on").fixture("write save");
    let policy = ResolvedSavePolicy { mode: SaveBackupMode::Off, ..policy };

    let restored =
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder)
            .fixture("restore");

    let safety = restored.safety_snapshot.fixture("the live saves were copied");
    assert_eq!(
        fs::read(policy.backup_dir.join(safety).join("GTASAsf1.b")).fixture("read the copy"),
        b"played on"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_restore_brings_back_a_save_folder_that_is_gone()
{
    let SnapshotFixture { root, saves, policy } = snapshot_fixture("restore-gone", SAMPLE_RETENTION);
    let snapshot = take_snapshot(&root, &policy);
    fs::remove_dir_all(&saves).fixture("remove the save folder");

    let restored =
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Unforced, SnapshotOrigin::CurrentFolder)
            .fixture("restore");

    assert!(restored.safety_snapshot.is_none(), "there was nothing to copy first");
    assert_eq!(fs::read(saves.join("GTASAsf1.b")).fixture("read restored"), b"one");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_snapshot_goes_to_its_own_set_while_another_holds_the_folder()
{
    // It used to go into the folder, where the other set took it for its own
    // progress and the snapshot's set never saw it.
    use crate::workspace::save_sets::{
        FolderHolder, HoldingSet, NewSaveSetSource, SaveRootSource, create_save_set, manifest_for_roots,
        materialize_revision, read_save_set_index, set_profile_save_set,
    };
    let root = env::temp_dir().join(format!("sa-mod-manager-restore-set-{}-{}", std::process::id(), unix_now()));
    let save_root = root.join("saves");
    fs::create_dir_all(&save_root).fixture("create fixture");
    let (save, settings) = (save_root.join("GTASAsf1.b"), save_root.join("gta_sa.set"));
    fs::write(&save, b"first").fixture("write save");
    fs::write(&settings, b"settings").fixture("write settings");
    let policy = ResolvedSavePolicy {
        adapter: None,
        package_saves: Some(gta_sa_save_spec()),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(save_root.clone()),
        backup_dir: root.join("backups"),
        retention: SAMPLE_DEFAULT_RETENTION,
    };
    let roots = [SaveRootSource { label: "saves", path: &save_root }];
    crate::workspace::write_profile_json(&root, &ProfileJson { name: "p".to_string(), ..Default::default() })
        .fixture("write profile");
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create main");
    set_profile_save_set(&root, "p", Some("main")).fixture("bind main");
    let snapshot = snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot exists");
    fs::write(&save, b"cheats").fixture("another set was played");
    create_save_set(&root, "cheats", None, NewSaveSetSource::Live(&roots)).fixture("create cheats");
    let held = manifest_for_roots(&root, &roots).fixture("look at the folder");
    FolderHolder::record(&root, &roots, Some(&HoldingSet::new(&root, "cheats")), None, &held).fixture("record it");
    let before = read_save_set_index(&root, "main").fixture("main").active;
    // Whose saves it has was decided when it was taken, not by the profile now.
    set_profile_save_set(&root, "p", Some("cheats")).fixture("bind cheats");

    let result = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Unforced, SnapshotOrigin::CurrentFolder)
        .fixture("restore");

    assert_eq!(result.save_set.as_deref(), Some("main"));
    assert_eq!(fs::read(&save).fixture("read"), b"cheats", "the folder stays the other set's");
    let active = read_save_set_index(&root, "main").fixture("main").active.fixture("active");
    assert_ne!(Some(&active), before.as_ref());
    let out = root.join("out");
    materialize_revision(&root, "main", &active, &[SaveRootSource { label: "saves", path: &out }]).fixture("look inside");
    assert_eq!(fs::read(out.join("GTASAsf1.b")).fixture("read"), b"first");
    assert_eq!(fs::read(out.join("gta_sa.set")).fixture("read"), b"settings", "with the set's other files");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
