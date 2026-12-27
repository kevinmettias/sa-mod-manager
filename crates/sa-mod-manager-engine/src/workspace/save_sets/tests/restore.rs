//! Materializing revisions: label pairing, corrupt objects, legacy revisions, contained manifest paths and read-only saves.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn materialize_pairs_roots_by_label_when_reordered()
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

    let target_first = root.join("target-first");
    let target_second = root.join("target-second");
    // Supplied in the opposite order; labels decide the pairing.
    let targets = [
        SaveRootSource {
            label: "second",
            path: &target_second,
        },
        SaveRootSource {
            label: "first",
            path: &target_first,
        },
    ];
    materialize_revision(&root, "pair", &active.id, &targets).fixture("materialize");
    assert_eq!(fs::read(target_first.join("a.save")).fixture("read"), b"one");
    assert_eq!(fs::read(target_second.join("b.save")).fixture("read"), b"two");
    assert!(!target_first.join("b.save").exists());
    assert!(!target_second.join("a.save").exists());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_corrupt_object_refuses_before_touching_the_target()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"one");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let index = read_save_set_index(&root, "main").fixture("index");
    let revision = index.revisions.first().expect("the first revision");
    let saved = revision
        .roots
        .first()
        .expect("the first root")
        .files
        .first()
        .expect("the first file");
    let object = save_object_path(&root, &saved.sha256);
    fs::write(&object, b"corrupted").fixture("corrupt the object store copy");

    let target = root.join("target");
    fs::create_dir_all(&target).fixture("target");
    fs::write(target.join("GTASAsf1.b"), b"existing").fixture("existing save");
    fs::write(target.join("keep.txt"), b"unrelated").fixture("unrelated file");
    let error = materialize_revision(
        &root,
        "main",
        &revision.id,
        &[SaveRootSource {
            label: "saves",
            path: &target,
        }],
    )
    .expect_err("a corrupt object must refuse the restore");
    assert!(
        format!("{error}").contains("does not match its manifest hash"),
        "{error}"
    );
    assert_eq!(
        fs::read(target.join("GTASAsf1.b")).fixture("existing save"),
        b"existing",
        "the target is untouched when preflight fails"
    );
    assert!(
        target.join("keep.txt").exists(),
        "nothing is deleted before every source is verified"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn materializes_a_legacy_revision_that_predates_the_object_store()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"legacy");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let index = read_save_set_index(&root, "main").fixture("index");
    let revision = index.revisions.first().expect("the first revision").clone();
    // Simulate an older revision: files under roots/, no object.
    let saved = revision
        .roots
        .first()
        .expect("the first root")
        .files
        .first()
        .expect("the first file");
    let object = save_object_path(&root, &saved.sha256);
    fs::remove_file(&object).fixture("remove object");
    let legacy = revision_directory(&root, "main", &revision.id)
        .join("roots")
        .join("0");
    fs::create_dir_all(&legacy).fixture("legacy dir");
    fs::write(legacy.join("GTASAsf1.b"), b"legacy").fixture("legacy file");
    let target = root.join("target");
    let targets = [SaveRootSource {
        label: "saves",
        path: &target,
    }];
    materialize_revision(&root, "main", &revision.id, &targets).fixture("materialize");
    assert_eq!(
        fs::read(target.join("GTASAsf1.b")).fixture("read"),
        b"legacy"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_save_set_manifest_cannot_name_a_file_outside_its_root()
{
    // A manifest path was refused only when absolute or holding `..`. On
    // Windows a path from the drive root (`\Users\...`) or naming a
    // drive (`D:x`) is neither, and joining it onto the save root
    // replaced the root, so a restore wrote the file wherever it named.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-set-escape-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    let object = root.join("object");
    let outside = root.join("outside.txt");
    fs::create_dir_all(&save_root).fixture("create fixture");
    fs::write(&object, b"payload").fixture("write fixture");
    let text = outside.display().to_string();
    let escaping = match text.find(':')
    {
        // The same file, named from the drive root without its drive.
        Some(colon) if cfg!(windows) => text[colon + 1..].to_string(),
        _ => "../outside.txt".to_string(),
    };
    let manifest = SaveRootManifest {
        label: "crafted".to_string(),
        files: vec![SaveFileManifest {
            path: escaping.clone(),
            sha256: sha256_file(&object).fixture("hash"),
            // literal: allow: the fixture value is the specimen under judgment
            bytes: 7,
            mtime_unix_nanos: None,
        }],
        // literal: allow: the fixture value is the specimen under judgment
        total_bytes: 7,
    };

    let result = replace_root_from_sources(&root, &save_root, &manifest, |_| object.clone());
    assert!(result.is_err(), "{escaping} is refused");
    assert!(!outside.exists(), "nothing is written outside the save root");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The two save slots the fixture marks read-only.
pub(super) const SAMPLE_READ_ONLY_SAVES: [&str; 2] = ["GTASAsf1.b", "GTASAsf2.b"];

#[test]
fn a_restore_replaces_and_removes_saves_marked_read_only()
{
    // Players mark saves read-only to keep them from being overwritten.
    // Windows refuses to replace or delete a read-only file, so restoring
    // a revision over them, or taking out a save it does not hold, failed
    // half way through the folder.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-save-set-read-only-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let save_root = root.join("saves");
    let object = root.join("object");
    fs::create_dir_all(&save_root).fixture("create fixture");
    fs::write(&object, b"snapshot").fixture("write object");
    let kept = save_root.join("GTASAsf1.b");
    let extra = save_root.join("GTASAsf2.b");
    for name in SAMPLE_READ_ONLY_SAVES
    {
        let path = save_root.join(name);
        fs::write(&path, b"current").fixture("write save");
        let mut permissions = fs::metadata(&path).fixture("metadata").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).fixture("mark read-only");
    }
    let size = fs::metadata(&object).fixture("object size").len();
    let manifest = SaveRootManifest {
        label: "saves".to_string(),
        files: vec![SaveFileManifest {
            path: "GTASAsf1.b".to_string(),
            sha256: sha256_file(&object).fixture("hash"),
            bytes: size,
            mtime_unix_nanos: None,
        }],
        total_bytes: size,
    };

    replace_root_from_sources(&root, &save_root, &manifest, |_| object.clone()).fixture("restore");

    assert_eq!(fs::read(&kept).fixture("read restored"), b"snapshot");
    assert!(!extra.exists(), "a save the revision does not hold is removed");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
