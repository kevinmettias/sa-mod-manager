//! Object sharing and garbage collection of unreferenced objects and orphan revision directories.

use crate::prelude::FixtureValue;
use super::*;

pub(super) const SAMPLE_AGE_SECS: u64 = 2 * 24 * 60 * 60;

#[test]
fn identical_files_share_an_object_and_gc_keeps_referenced_objects()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "a.save", b"same");
    write_save(&live, "b.save", b"same");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let object_count = fs::read_dir(save_objects_root(&root))
        .fixture("objects")
        .count();
    assert_eq!(object_count, 1);

    // An unreferenced object older than the grace period is reported and
    // removed; the used one stays.
    let orphan = save_object_path(&root, "deadbeef");
    fs::write(&orphan, b"orphan").fixture("orphan");
    fs::File::options()
        .write(true)
        .open(&orphan)
        .fixture("open orphan")
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_AGE_SECS))
        .fixture("age orphan");
    let dry = prune_save_objects(&root, DryRun::Check).fixture("dry run");
    assert_eq!(dry.removed, 0);
    assert_eq!(dry.objects, SAMPLE_FILE_COUNT);
    let pruned = prune_save_objects(&root, DryRun::Apply).fixture("prune");
    assert_eq!(pruned.removed, 1);
    assert!(!orphan.exists());
    let remaining = fs::read_dir(save_objects_root(&root))
        .fixture("objects")
        .count();
    assert_eq!(remaining, 1);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn object_gc_keeps_the_objects_of_a_capture_still_in_flight()
{
    // A capture stores its objects before its revision reaches the index.
    // GC treated every object no indexed revision names as unused, so one
    // running alongside a session end trashed the new objects and the
    // revision committed pointing at missing files. Fresh orphan revision
    // directories were already kept for a live writer; their objects must
    // be too, including an old object the capture reuses.
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"indexed");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");

    let fresh_source = root.join("in-flight.b");
    fs::write(&fresh_source, b"new progress").fixture("write source");
    let fresh_hash = sha256_file(&fresh_source).fixture("hash");
    ensure_save_object(&root, &fresh_source, &fresh_hash).fixture("store a fresh object");

    let reused_source = root.join("reused.b");
    fs::write(&reused_source, b"older content").fixture("write source");
    let reused_hash = sha256_file(&reused_source).fixture("hash");
    ensure_save_object(&root, &reused_source, &reused_hash).fixture("store");
    let object_path = save_object_path(&root, &reused_hash);
    fs::File::options()
        .write(true)
        .open(object_path)
        .fixture("open object")
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(SAMPLE_AGE_SECS))
        .fixture("age the object");
    ensure_save_object(&root, &reused_source, &reused_hash).fixture("the capture reuses it");

    prune_save_objects(&root, DryRun::Apply).fixture("gc alongside the capture");

    assert!(save_object_path(&root, &fresh_hash).is_file(), "the fresh object is kept");
    assert!(save_object_path(&root, &reused_hash).is_file(), "the reused object is kept");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn gc_moves_an_unindexed_old_revision_directory_to_trash()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"one");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let orphan = revision_directory(&root, "main", "interrupted-capture");
    fs::create_dir_all(orphan.join("roots").join("0")).fixture("orphan dir");
    let file = orphan.join("roots").join("0").join("GTASAsf9.b");
    fs::write(&file, b"partial").fixture("orphan file");
    fs::File::options()
        .write(true)
        .open(&file)
        .fixture("open orphan")
        .set_modified(SystemTime::now() - Duration::from_secs(SAMPLE_AGE_SECS))
        .fixture("age orphan");
    let indexed = read_save_set_index(&root, "main")
        .fixture("index")
        .revisions
        .first()
        .expect("the first revision")
        .id
        .clone();

    let report = prune_save_objects(&root, DryRun::Apply).fixture("prune");
    assert_eq!(report.orphan_revisions, 1);
    assert!(!orphan.exists());
    assert!(
        revision_directory(&root, "main", &indexed).exists(),
        "an indexed revision is never touched"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
