//! Tests of the restore guards: newer saves, damaged snapshots and files outside the save folder are refused.

use crate::prelude::FixtureValue;
use crate::workspace::saves_reconstruction::restore_save_snapshot;
use super::super::snapshot::{SnapshotFile, write_snapshot_manifest};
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

    let refused = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Unforced)
        .expect_err("newer save is protected");
    assert!(refused.to_string().contains("newer"));

    let restored = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced)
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

    let err = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced)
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

    let err = restore_save_snapshot(&root, &policy, &directory.display().to_string(), ForceMode::Forced)
        .expect_err("a file outside the save folder is refused");
    assert!(err.to_string().contains("outside the save folder"), "{err}");
    assert!(!root.join("escaped.txt").exists(), "nothing is written outside the save folder");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
