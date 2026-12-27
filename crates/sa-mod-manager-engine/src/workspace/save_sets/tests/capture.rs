//! Creating and capturing sets: multiple roots, semantic save metadata, interrupted and idempotent captures.

use crate::prelude::FixtureValue;
use super::*;

pub(super) const SAMPLE_MONEY: i32 = 5_000;

pub(super) const SAMPLE_POINTS: u16 = 12;

pub(super) const SAMPLE_SLOT: u8 = 2;

#[test]
fn creates_captures_and_materializes_a_set()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"one");
    write_save(&live, "GTASAsf2.b", b"two");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    let created = create_save_set(
        &root,
        "main",
        Some("main campaign"),
        NewSaveSetSource::Live(&roots),
    )
    .fixture("create");
    assert_eq!(created.revisions, 1);

    // A capture reflects a deletion but the old revision keeps the file.
    fs::remove_file(live.join("GTASAsf2.b")).fixture("delete save");
    write_save(&live, "GTASAsf1.b", b"one-updated");
    let captured = capture_save_set(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "after a session",
        source: "session",
        make_active: true,
        options: CaptureOptions::default(),
    })
        .fixture("capture");
    assert_eq!(captured.file_count, 1);
    let index = read_save_set_index(&root, "main").fixture("index");
    let first = index.revisions.first().expect("the first revision");
    assert_eq!(first.file_count, SAMPLE_FILE_COUNT);
    // Content lives in the shared object store, not per-revision copies.
    assert!(save_objects_root(&root).is_dir());
    assert!(!revision_directory(&root, "main", &first.id)
        .join("roots")
        .exists());

    // Materialize the first revision into a different root.
    let target = root.join("target");
    let target_roots = [SaveRootSource {
        label: "saves",
        path: &target,
    }];
    materialize_revision(&root, "main", &first.id, &target_roots).fixture("materialize");
    assert_eq!(fs::read(target.join("GTASAsf2.b")).fixture("read"), b"two");
    assert_eq!(fs::read(target.join("GTASAsf1.b")).fixture("read"), b"one");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn supports_multiple_roots()
{
    let root = fixture();
    let first = root.join("first");
    let second = root.join("second");
    write_save(&first, "a.save", b"one");
    write_save(&second, "b.save", b"two");
    let roots = [
        SaveRootSource {
            label: "first",
            path: &first,
        },
        SaveRootSource {
            label: "second",
            path: &second,
        },
    ];
    create_save_set(&root, "pair", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let index = read_save_set_index(&root, "pair").fixture("index");
    let active = find_revision(&index, None).fixture("active");
    assert_eq!(active.roots.len(), SAMPLE_FILE_COUNT);
    assert_eq!(active.roots.first().expect("the first root").label, "first");
    assert_eq!(active.roots.get(1).expect("the second root").label, "second");

    let target_first = root.join("target-first");
    let target_second = root.join("target-second");
    let targets = [
        SaveRootSource {
            label: "first",
            path: &target_first,
        },
        SaveRootSource {
            label: "second",
            path: &target_second,
        },
    ];
    materialize_revision(&root, "pair", &active.id, &targets).fixture("materialize");
    assert_eq!(fs::read(target_first.join("a.save")).fixture("read"), b"one");
    assert_eq!(fs::read(target_second.join("b.save")).fixture("read"), b"two");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[cfg(test)]
#[test]
fn captures_semantic_metadata_from_a_valid_save()
{
    let root = fixture();
    // Save details come from the plugin of the game installed at the root.
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write the game");
    let live = root.join("live");
    fs::create_dir_all(&live).fixture("live");
        let sample_save_bytes_value_9 =
        super::super::super::save_inspect::sample_save_bytes(SAMPLE_MONEY, SAMPLE_POINTS);
    fs::write(
        live.join("GTASAsf2.b"),sample_save_bytes_value_9,
    )
    .fixture("save file");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let index = read_save_set_index(&root, "main").fixture("index");
    let metadata = index
        .revisions
        .first()
        .expect("the first revision")
        .save_metadata
        .as_ref()
        .fixture("save metadata");
    assert!(metadata.checksum_ok);
    assert_eq!(metadata.facts.get("money"), Some(&i64::from(SAMPLE_MONEY).into()));
    assert_eq!(metadata.facts.get("completed"), Some(&super::super::super::save_inspect::sample_save_completed(SAMPLE_POINTS).into()));
    assert_eq!(metadata.slot, Some(SAMPLE_SLOT));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_capture_interrupted_before_its_index_entry_can_be_retried()
{
    // A session's capture id is fixed (`pending_capture_id`). A capture
    // that failed or was interrupted after creating its revision directory
    // but before the index recorded it left the directory behind, and
    // every retry with that id failed "save revision directory already
    // exists", so ending or recovering the session was blocked until gc
    // swept the orphan a day later.
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"one");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let orphan = revision_directory(&root, "main", "session-main-1");
    fs::create_dir_all(&orphan).fixture("leave an interrupted capture's directory");
    write_save(&live, "GTASAsf1.b", b"progress");

    let revision = capture_save_set_with_options(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "managed session end",
        source: "session",
        make_active: true,
        options: CaptureOptions {
            parent_override: None,
            revision_id: Some("session-main-1"),
        },
    })
    .fixture("the retried capture succeeds");
    assert_eq!(revision.id, "session-main-1");
    assert!(orphan.join("revision.json").is_file(), "the revision is written in full");
    let index = read_save_set_index(&root, "main").fixture("index");
    assert_eq!(index.active.as_deref(), Some("session-main-1"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_explicit_capture_id_is_idempotent_until_the_saves_change()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"one");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let capture = |id: &str| {
        capture_save_set_with_options(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "managed session end",
            source: "session",
            make_active: true,
            options: CaptureOptions {
                parent_override: None,
                revision_id: Some(id),
            },
        })
        .fixture("capture")
    };
    let first = capture("session-main-1");
    assert_eq!(first.id, "session-main-1");
    let before = read_save_set_index(&root, "main")
        .fixture("index")
        .revisions
        .len();
    let again = capture("session-main-1");
    assert_eq!(again.id, first.id, "the same capture is adopted");
    assert_eq!(
        read_save_set_index(&root, "main")
            .fixture("index")
            .revisions
            .len(),
        before,
        "adopting does not append a duplicate revision"
    );

    write_save(&live, "GTASAsf1.b", b"progress after the crash");
    let newer = capture("session-main-1");
    assert_ne!(
        newer.id, "session-main-1",
        "changed saves must become a new revision, not overwrite history"
    );
    assert_eq!(
        read_save_set_index(&root, "main")
            .fixture("index")
            .revisions
            .len(),
        before + 1
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
