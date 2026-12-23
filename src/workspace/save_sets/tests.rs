//! Tests of save sets, one file per operation under judgment, and the fixture game roots and saves they build on.

use super::*;

mod fixtures;
mod capture;
mod restore;
mod object_gc;
mod revision_import;
mod artifact_links;
mod revision_labels;
mod branching;
mod profile_binding;
mod revision_diff;
#[cfg(feature = "game-support")]
mod save_times;

use self::fixtures::SAMPLE_FILE_COUNT;
use self::fixtures::fixture;
use self::fixtures::write_save;

#[test]
fn save_set_index_refuses_duplicate_revision_ids()
{
    let root = fixture();
    let revision = SaveSetRevision {
        id: "duplicate".to_string(),
        captured_unix: 1,
        reason: "test".to_string(),
        source: "live".to_string(),
        parent: None,
        label: None,
        tags: Vec::new(),
        capture_provider: None,
        capture_format: None,
        linked_artifacts: Vec::new(),
        save_metadata: None,
        roots: Vec::new(),
        file_count: 0,
        total_bytes: 0,
    };
    let index = SaveSetIndex {
        version: 1,
        name: "main".to_string(),
        revisions: vec![revision.clone(), revision],
        active: Some("duplicate".to_string()),
        last_live: None,
    };
    write_save_set_index(&root, &index).fixture("write duplicate index");
    let error = read_save_set_index(&root, "main").expect_err("duplicate revisions are refused");
    assert!(error.to_string().contains("more than once"), "{error}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn save_set_index_refuses_duplicate_linked_artifacts()
{
    let root = fixture();
    let artifact = LinkedArtifact {
        provider: "input-lab".to_string(),
        format: Some("recording".to_string()),
        format_valid: Some(true),
        format_notes: Vec::new(),
        emulator_context: None,
        path: "artifact.json".to_string(),
        sha256: "abc".to_string(),
    };
    let revision = SaveSetRevision {
        id: "one".to_string(),
        captured_unix: 1,
        reason: "test".to_string(),
        source: "live".to_string(),
        parent: None,
        label: None,
        tags: Vec::new(),
        capture_provider: None,
        capture_format: None,
        linked_artifacts: vec![artifact.clone(), artifact],
        save_metadata: None,
        roots: Vec::new(),
        file_count: 0,
        total_bytes: 0,
    };
    let index = SaveSetIndex {
        version: 1,
        name: "main".to_string(),
        revisions: vec![revision],
        active: Some("one".to_string()),
        last_live: None,
    };
    write_save_set_index(&root, &index).fixture("write duplicate artifacts");
    let error = read_save_set_index(&root, "main").expect_err("duplicate links are refused");
    assert!(error.to_string().contains("more than once"), "{error}");
    assert!(error.to_string().contains("artifact.json"), "{error}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn save_set_index_refuses_duplicate_root_labels_and_file_paths()
{
    let root = fixture();
    let file = SaveFileManifest {
        path: "slot.b".to_string(),
        sha256: "abc".to_string(),
        bytes: 1,
        mtime_unix_nanos: None,
    };
    let revision = SaveSetRevision {
        id: "one".to_string(),
        captured_unix: 1,
        reason: "test".to_string(),
        source: "live".to_string(),
        parent: None,
        label: None,
        tags: Vec::new(),
        capture_provider: None,
        capture_format: None,
        linked_artifacts: Vec::new(),
        save_metadata: None,
        roots: vec![
            SaveRootManifest {
                label: "saves".to_string(),
                files: vec![file.clone(), file],
                total_bytes: 2,
            },
        ],
        file_count: 2,
        total_bytes: 2,
    };
    let index = SaveSetIndex {
        version: 1,
        name: "main".to_string(),
        revisions: vec![revision],
        active: Some("one".to_string()),
        last_live: None,
    };
    write_save_set_index(&root, &index).fixture("write duplicate files");
    let error = read_save_set_index(&root, "main").expect_err("duplicate files are refused");
    assert!(error.to_string().contains("slot.b"), "{error}");
    assert!(error.to_string().contains("more than once"), "{error}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
