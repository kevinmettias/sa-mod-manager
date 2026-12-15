//! Importing snapshots and machine-state files as revisions, and refusing unknown providers or restoring machine state.

use crate::prelude::FixtureValue;
use super::*;

pub(super) const SHA256_BYTES: usize = 32;

#[test]
fn imports_a_runtime_snapshot_as_a_labelled_revision()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"live");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let snapshot = root.join("runtime-snapshot");
    fs::create_dir_all(&snapshot).fixture("snapshot");
    fs::write(snapshot.join("GTASAsf1.b"), b"checkpoint").fixture("file");
    let imported = import_save_revision(ImportSaveRevision {
        game_root: &root,
        save_set: "main",
        source_root: &snapshot,
        reason: "runtime checkpoint",
        source_label: "runtime",
        label: Some("Before Mission 12"),
        tags: &["checkpoint".to_string()],
        provider: Some("runtime"),
        format: Some("mission-checkpoint"),
        make_active: true,
    })
    .fixture("import");
    assert_eq!(imported.source, "runtime");
    assert_eq!(imported.label.as_deref(), Some("Before Mission 12"));
    assert_eq!(imported.capture_provider.as_deref(), Some("runtime"));
    assert_eq!(imported.capture_format.as_deref(), Some("mission-checkpoint"));
    let index = read_save_set_index(&root, "main").fixture("index");
    assert_eq!(index.active.as_deref(), Some(imported.id.as_str()));

    let target = root.join("target");
    let targets = [SaveRootSource {
        label: "saves",
        path: &target,
    }];
    materialize_revision(&root, "main", &imported.id, &targets).fixture("materialize");
    assert_eq!(fs::read(target.join("GTASAsf1.b")).fixture("read"), b"checkpoint");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn rejects_an_unknown_capture_provider()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"live");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let snapshot = root.join("snapshot");
    fs::create_dir_all(&snapshot).fixture("snapshot");
    fs::write(snapshot.join("GTASAsf1.b"), b"checkpoint").fixture("file");
    let error = import_save_revision(ImportSaveRevision {
        game_root: &root,
        save_set: "main",
        source_root: &snapshot,
        reason: "unknown provider",
        source_label: "bogus",
        label: None,
        tags: &[],
        provider: Some("bogus"),
        format: None,
        make_active: false,
    })
    .expect_err("unknown provider must be refused");
    assert!(
        matches!(error, AppError::Usage(ref message) if message.contains("unknown capture provider")),
        "{error}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn imports_a_single_emulator_state_file_as_a_machine_state_revision()
{
    use std::io::Write;
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"one");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots))
        .fixture("set");
    let state = root.join("game.p2s");
    let file = fs::File::create(&state).fixture("state file");
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    writer
        .start_file("PCSX2 Savestate Version.id", options)
        .fixture("version entry");
    writer.write_all(b"2.0").fixture("version");
    writer
        .start_file("eeMemory.bin", options)
        .fixture("memory entry");
    writer.write_all(&[0u8; SHA256_BYTES]).fixture("memory");
    writer.finish().fixture("finish state");
    let original = fs::read(&state).fixture("state bytes");

    let revision = import_save_revision(ImportSaveRevision {
        game_root: &root,
        save_set: "main",
        source_root: &state,
        reason: "emulator checkpoint",
        source_label: "emulator",
        label: Some("before the chase"),
        tags: &["emulator".to_string()],
        provider: Some("emulator"),
        format: None,
        make_active: true,
    })
    .fixture("import emulator state");
    assert_eq!(revision.capture_provider.as_deref(), Some("emulator"));
    assert_eq!(revision.capture_format.as_deref(), Some("pcsx2-p2s"));
    assert_eq!(revision.file_count, 1);
    let imported = revision
        .roots
        .first()
        .expect("the imported root")
        .files
        .first()
        .expect("the imported file");
    assert_eq!(imported.path, "game.p2s");
    let index = read_save_set_index(&root, "main").fixture("index");
    assert_eq!(index.active.as_deref(), Some(revision.id.as_str()));
    assert_eq!(fs::read(&state).fixture("state after"), original);
    let staging = state_directory(&root).join("import-staging");
    assert_eq!(
        fs::read_dir(&staging).map(|entries| entries.count()).unwrap_or(0),
        0,
        "the staging copy is removed after its objects are stored"
    );

    // A corrupt state is refused before anything is stored, and a
    // save-file/link artifact cannot masquerade as a one-file revision.
    let bad = root.join("bad.p2s");
    fs::write(&bad, b"not a zip").fixture("bad state");
    assert!(
        import_save_revision(ImportSaveRevision {
            game_root: &root,
            save_set: "main",
            source_root: &bad,
            reason: "bad",
            source_label: "emulator",
            label: None,
            tags: &[],
            provider: Some("emulator"),
            format: None,
            make_active: false,
        })
        .is_err()
    );
    let trace = root.join("run.toml");
    fs::write(&trace, b"profile = \"Gamepad\"\narrivals = []\n").fixture("trace");
    let error = import_save_revision(ImportSaveRevision {
        game_root: &root,
        save_set: "main",
        source_root: &trace,
        reason: "trace",
        source_label: "input-lab",
        label: None,
        tags: &[],
        provider: Some("input-lab"),
        format: Some("xvpe-input-trace"),
        make_active: false,
    })
    .expect_err("an input recording is a linked artifact");
    assert!(format!("{error}").contains("single file"), "{error}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn machine_state_revisions_are_import_only_and_never_restored()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"live");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let snapshot = root.join("emulator-state");
    fs::create_dir_all(&snapshot).fixture("snapshot");
    fs::write(snapshot.join("state.bin"), b"machine").fixture("state");
    let revision = import_save_revision(ImportSaveRevision {
        game_root: &root,
        save_set: "main",
        source_root: &snapshot,
        reason: "emulator state",
        source_label: "emulator",
        label: None,
        tags: &[],
        provider: Some("emulator"),
        format: Some("pcsx2"),
        make_active: true,
    })
    .fixture("import emulator state");
    let target = root.join("target");
    fs::create_dir_all(&target).fixture("target");
    fs::write(target.join("GTASAsf1.b"), b"live save").fixture("live save");
    let error = materialize_revision(
        &root,
        "main",
        &revision.id,
        &[SaveRootSource {
            label: "saves",
            path: &target,
        }],
    )
    .expect_err("machine state is not a save-file restore");
    assert!(
        format!("{error}").contains("does not represent save files"),
        "{error}"
    );
    assert_eq!(
        fs::read(target.join("GTASAsf1.b")).fixture("live save"),
        b"live save",
        "the save root is untouched"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
