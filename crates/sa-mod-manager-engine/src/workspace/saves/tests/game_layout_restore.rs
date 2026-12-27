//! Tests that snapshots of each game's save layout restore to the same places.

use crate::prelude::FixtureValue;
use crate::workspace::saves_reconstruction::{SnapshotOrigin, restore_save_snapshot};
use super::*;

#[test]
fn saints_row3_snapshots_restore_remote_saves()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-sr3-snapshot-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("remote");
    fs::create_dir_all(&save_root).fixture("create fixture");
    let save = save_root.join("sr3save_00.sr3s_pc");
    fs::write(&save, b"save-data").fixture("write fixture");
    fs::write(save_root.join("savedir.sr3d_pc"), b"dir").fixture("write fixture");
    let policy = ResolvedSavePolicy {
        adapter: GameId::parse("saints-row-3-remastered").ok(),
        package_saves: Some(saints_row3_save_spec()),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(save_root.clone()),
        backup_dir: state_directory(&root).join("save-backups"),
        retention: SAMPLE_RETENTION,
    };
    let snapshot = snapshot_saves(&root, "p", &policy, "test")
        .fixture("snapshot")
        .fixture("a Saints Row 3 snapshot exists");
    assert!(snapshot
        .files
        .iter()
        .any(|file| file.name == "sr3save_00.sr3s_pc"));

    fs::write(&save, b"changed").fixture("change save");
    restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder).fixture("restore");
    assert_eq!(fs::read(&save).fixture("read restored"), b"save-data");
    let history = crate::workspace::saves_reconstruction::restore_history(&root);
    assert_eq!(history.len(), SAMPLE_COUNT);
    let started = history.first().fixture("the restore-started record");
    let restored = history.get(1).fixture("the restored record");
    assert_eq!(started.get("kind"), Some(&serde_json::json!("restore-started")));
    assert_eq!(restored.get("kind"), Some(&serde_json::json!("restored")));
    assert_eq!(started.get("snapshot"), restored.get("snapshot"));
    assert!(
        started.get("safety_snapshot").is_some_and(serde_json::Value::is_string),
        "the pre-restore safety snapshot is recorded before copying"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn saints_row2_snapshots_restore_bbsave_files()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-sr2-snapshot-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    fs::create_dir_all(&save_root).fixture("create fixture");
    let save = save_root.join("_100.bbsave");
    fs::write(&save, b"save-data").fixture("write fixture");
    fs::write(save_root.join("settings.dat"), b"settings").fixture("write fixture");
    let policy = ResolvedSavePolicy {
        adapter: GameId::parse("saints-row-2").ok(),
        package_saves: Some(saints_row2_save_spec()),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(save_root.clone()),
        backup_dir: state_directory(&root).join("save-backups"),
        retention: SAMPLE_RETENTION,
    };
    let snapshot = snapshot_saves(&root, "p", &policy, "test")
        .fixture("snapshot")
        .fixture("a Saints Row 2 snapshot exists");
    assert!(snapshot
        .files
        .iter()
        .any(|file| file.name == "_100.bbsave"));
    assert!(snapshot
        .files
        .iter()
        .any(|file| file.name == "settings.dat"));

    fs::write(&save, b"changed").fixture("change save");
    restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder).fixture("restore");
    assert_eq!(fs::read(&save).fixture("read restored"), b"save-data");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn gta_v_snapshots_restore_profile_subfolders()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gta-v-snapshot-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    let profile_dir = save_root.join("Profiles").join("abc123");
    fs::create_dir_all(&profile_dir).fixture("create fixture");
    let save = profile_dir.join("SGTA50015");
    fs::write(&save, b"save-data").fixture("write fixture");
    let policy = ResolvedSavePolicy {
        adapter: GameId::parse("gta-v").ok(),
        package_saves: Some(rockstar_profile_save_spec("sgta5")),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(save_root.clone()),
        backup_dir: state_directory(&root).join("save-backups"),
        retention: SAMPLE_RETENTION,
    };
    let snapshot = snapshot_saves(&root, "p", &policy, "test")
        .fixture("snapshot")
        .fixture("a GTA V snapshot exists");
    assert!(snapshot
        .files
        .iter()
        .any(|file| file.name == "Profiles/abc123/SGTA50015"));

    fs::write(&save, b"changed").fixture("change save");
    restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder).fixture("restore");
    assert_eq!(fs::read(&save).fixture("read restored"), b"save-data");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn gta_iv_snapshots_preserve_profile_subfolders()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gta-iv-saves-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    let profile_dir = save_root.join("Profiles").join("ABC123");
    fs::create_dir_all(&profile_dir).fixture("create fixture");
    let save = profile_dir.join("SGTA410");
    fs::write(&save, b"save-data").fixture("write fixture");
    let policy = ResolvedSavePolicy {
        adapter: GameId::parse("gta-iv").ok(),
        package_saves: Some(rockstar_profile_save_spec("sgta4")),
        mode: SaveBackupMode::Snapshot,
        save_root: SaveRootLookup::Found(save_root.clone()),
        backup_dir: state_directory(&root).join("save-backups"),
        retention: SAMPLE_RETENTION,
    };
    let snapshot = snapshot_saves(&root, "p", &policy, "test")
        .fixture("snapshot")
        .fixture("a GTA IV snapshot exists");
    assert!(snapshot
        .files
        .iter()
        .any(|file| file.name == "Profiles/ABC123/SGTA410"));

    fs::write(&save, b"changed").fixture("change save");
    restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced, SnapshotOrigin::CurrentFolder).fixture("restore");
    assert_eq!(fs::read(&save).fixture("read restored"), b"save-data");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
