//! Tests of the save provenance log: which profile wrote a save, reconstruction, and history availability.

use crate::prelude::FixtureValue;
use crate::workspace::saves_reconstruction::{
    append_jsonl, profile_for_save, provenance_path, record_current_saves, reconstruct_save,
};
use super::*;

#[test]
fn save_profile_record_and_reconstruction_are_labelled_inference()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-reconstruct-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let provenance = state_directory(&root).join("provenance");
    fs::create_dir_all(&provenance).fixture("create fixture");
    let archives = root.join("mods");
    fs::create_dir_all(&archives).fixture("create fixture");
    fs::write(archives.join("old.zip"), b"zip").fixture("write fixture");
    let now = unix_now();
    fs::write(
        provenance.join("saves.jsonl"),
        format!(
            "{{\"version\":1,\"save\":\"GTASAsf2.b\",\"mtime_unix\":{now},\"profile\":\"save-era\",\"journal\":\"run-x.journal\",\"snapshot\":null}}\n"
        ),
    )
    .fixture("write fixture");

    let record = profile_for_save(&root, "GTASAsf2.b").fixture("record matches");
    assert_eq!(record.profile, "save-era");

    let reconstruction = reconstruct_save(&root, "GTASAsf2.b", std::slice::from_ref(&archives))
        .fixture("reconstruct");
    assert!(reconstruction.inference);
    assert_eq!(reconstruction.save_mtime_unix, now);
    assert!(
        reconstruction
            .candidates
            .iter()
            .any(|candidate| candidate.archive.ends_with("old.zip"))
    );
    assert!(
        reconstruction
            .candidates
            .iter()
            .all(|candidate| candidate.confidence == "high")
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn record_current_saves_makes_manual_launches_answerable()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-record-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    fs::create_dir_all(&save_root).expect("create fixture");
    fs::write(save_root.join("GTASAsf2.b"), b"save").expect("write fixture");
    let policy = ResolvedSavePolicy {
        adapter: None,
        package_saves: Some(gta_sa_save_spec()),
        mode: SaveBackupMode::Off,
        save_root: SaveRootLookup::Found(save_root),
        backup_dir: root.join("backups"),
        retention: 1,
    };
    let recorded = record_current_saves(&root, "manual-profile", &policy)
        .expect("record saves");
    assert_eq!(recorded, 1);
    let record = profile_for_save(&root, "GTASAsf2.b").expect("record is found");
    assert_eq!(record.profile, "manual-profile");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn save_history_marks_pruned_snapshots_unavailable()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-history-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    let present = root.join("present-snapshot");
    fs::create_dir_all(&present).expect("create fixture");
    let missing = root.join("pruned-snapshot");
    let path = provenance_path(&root, "saves.jsonl");
    append_jsonl(
        &path,
        &serde_json::json!({
            "version": 1,
            "kind": "snapshot",
            "directory": present.display().to_string(),
        }),
    )
    .expect("append provenance");
    append_jsonl(
        &path,
        &serde_json::json!({
            "version": 1,
            "kind": "snapshot",
            "directory": missing.display().to_string(),
        }),
    )
    .expect("append provenance");
    append_jsonl(
        &path,
        &serde_json::json!({"version": 1, "kind": "observed", "save": "GTASAsf1.b"}),
    )
    .expect("append provenance");
    let history = crate::workspace::saves_reconstruction::save_history(&root);
    assert_eq!(history.len(), SAMPLE_THREE);
    assert_eq!(
        history.first().expect("the present snapshot").get("available"),
        Some(&serde_json::Value::Bool(true))
    );
    assert_eq!(
        history.get(1).expect("the missing snapshot").get("available"),
        Some(&serde_json::Value::Bool(false))
    );
    assert!(
        history.get(SAMPLE_COUNT).expect("the observed save").get("available").is_none(),
        "an observed save is not a snapshot"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}
