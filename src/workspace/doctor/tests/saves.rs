//! Tests for save-set, linked-artifact and bound-set findings.

use crate::prelude::FixtureValue;
use super::*;

pub(super) const SAMPLE_BYTES: u64 = 2;

pub(super) const SAMPLE_FILE_COUNT: usize = 2;

#[test]
fn doctor_reports_missing_linked_artifacts()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-artifacts-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let set = super::super::super::save_sets::save_sets_root(&root).join("main");
    fs::create_dir_all(&set).fixture("set dir");
    let missing = root.join("input-recording.json");
    fs::write(
        set.join("index.json"),
        serde_json::json!({
            "version": 1,
            "name": "main",
            "active": "rev1",
            "revisions": [{
                "id": "rev1",
                "captured_unix": 1,
                "reason": "test",
                "source": "live",
                "roots": [],
                "file_count": 0,
                "total_bytes": 0,
                "linked_artifacts": [{
                    "provider": "input-lab",
                    "format": "events",
                    "path": missing.display().to_string(),
                    "sha256": "sha256:test"
                }]
            }]
        })
        .to_string(),
    )
    .fixture("index");
    let mut findings = Vec::new();
    collect_save_set_findings(&root, &mut findings);
    let artifact = findings
        .iter()
        .find(|finding| finding.id == "saves.linked-artifact-missing")
        .fixture("artifact finding");
    let first_evidence = artifact.evidence.first().fixture("the artifact finding names its evidence");
    assert!(first_evidence.contains("input-recording.json"));
    remove_fixture(&root);
}

#[test]
fn doctor_reports_a_bound_machine_state_save_set()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-bound-set-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    profile
        .extra
        .insert("save_set".to_string(), serde_json::json!("main"));
    write_profile_json(&root, &profile).fixture("profile");
    let set = super::super::super::save_sets::save_sets_root(&root).join("main");
    fs::create_dir_all(&set).fixture("set dir");
    let index = |provider: &str| {
        serde_json::json!({
            "version": 1,
            "name": "main",
            "active": "rev1",
            "revisions": [{
                "id": "rev1",
                "captured_unix": 1,
                "reason": "test",
                "source": "import",
                "capture_provider": provider,
                "roots": [],
                "file_count": 0,
                "total_bytes": 0
            }]
        })
        .to_string()
    };
    fs::write(set.join("index.json"), index("emulator")).fixture("index");
    let mut findings = Vec::new();
    collect_bound_save_set_findings(&root, "p", &mut findings);
    let [finding] = findings.as_slice() else {
        panic!("expected one finding, got {findings:?}");
    };
    assert_eq!(finding.id, "saves.bound-machine-state");
    assert!(finding.evidence.iter().any(|line| line == "main"));

    fs::write(set.join("index.json"), index("save-file")).fixture("index");
    let mut findings = Vec::new();
    collect_bound_save_set_findings(&root, "p", &mut findings);
    assert!(findings.is_empty(), "a file-state set is playable");
    remove_fixture(&root);
}

#[test]
fn doctor_reports_save_files_missing_from_storage()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-save-objects-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let sets = super::super::super::save_sets::save_sets_root(&root);
    let set = sets.join("main");
    fs::create_dir_all(set.join("revisions").join("rev1").join("roots").join("0"))
        .fixture("revision dir");
    fs::write(
        set.join("revisions")
            .join("rev1")
            .join("roots")
            .join("0")
            .join("GTASAsf2.b"),
        b"legacy",
    )
    .fixture("legacy copy");
    fs::write(
        set.join("index.json"),
        serde_json::json!({
            "version": 1,
            "name": "main",
            "active": "rev1",
            "revisions": [{
                "id": "rev1",
                "captured_unix": 1,
                "reason": "test",
                "source": "live",
                "roots": [{
                    "label": "saves",
                    "total_bytes": SAMPLE_BYTES,
                    "files": [
                        {"path": "GTASAsf1.b", "sha256": "sha256:missing", "bytes": 1},
                        {"path": "GTASAsf2.b", "sha256": "sha256:legacy", "bytes": 1}
                    ]
                }],
                "file_count": SAMPLE_FILE_COUNT,
                "total_bytes": SAMPLE_BYTES
            }]
        })
        .to_string(),
    )
    .fixture("index");
    let mut findings = Vec::new();
    collect_save_set_findings(&root, &mut findings);
    let [finding] = findings.as_slice() else {
        panic!("expected one finding, got {findings:?}");
    };
    assert_eq!(finding.id, "saves.objects-missing");
    let [evidence] = finding.evidence.as_slice() else {
        panic!("legacy copies are not damage: expected one evidence line, got {:?}", finding.evidence);
    };
    assert!(evidence.contains("GTASAsf1.b"));
    remove_fixture(&root);
}
