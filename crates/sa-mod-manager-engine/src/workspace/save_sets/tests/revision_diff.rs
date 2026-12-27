//! Comparing two revisions by path and by semantic save progress.

use crate::prelude::FixtureValue;
use super::*;

pub(super) const OLD_MONEY: i32 = 100;

pub(super) const OLD_POINTS: u16 = 5;

pub(super) const NEW_MONEY: i32 = 200;

pub(super) const NEW_POINTS: u16 = 6;

#[cfg(test)]
#[test]
fn diff_reports_semantic_save_progress()
{
    let root = fixture();
    // Save details come from the plugin of the game installed at the root.
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write the game");
    let live = root.join("live");
    fs::create_dir_all(&live).fixture("live");
        let sample_save_bytes_value_8 =
        super::super::super::save_inspect::sample_save_bytes(OLD_MONEY, OLD_POINTS);
    fs::write(
        live.join("GTASAsf2.b"),sample_save_bytes_value_8,
    )
    .fixture("first save");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let first = read_save_set_index(&root, "main")
        .fixture("index")
        .revisions
        .first()
        .expect("the first revision")
        .id
        .clone();
        let sample_save_bytes_value_7 =
        super::super::super::save_inspect::sample_save_bytes(NEW_MONEY, NEW_POINTS);
    fs::write(
        live.join("GTASAsf2.b"),sample_save_bytes_value_7,
    )
    .fixture("second save");
    let second = capture_save_set(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "progress",
        source: "session",
        make_active: true,
        options: CaptureOptions::default(),
    })
        .fixture("capture");
    let diff = diff_save_revisions(&root, "main", &first, &second.id).fixture("diff");
    assert_eq!(
        diff.from_save.as_ref().and_then(|save| return save.facts.get("money")),
        Some(&i64::from(OLD_MONEY).into())
    );
    assert_eq!(diff.to_save.as_ref().and_then(|save| return save.facts.get("money")), Some(&i64::from(NEW_MONEY).into()));
    assert_eq!(
        diff.to_save.as_ref().and_then(|save| return save.facts.get("completed")),
        Some(&super::super::super::save_inspect::sample_save_completed(NEW_POINTS).into())
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn diffs_two_revisions_by_path()
{
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"one");
    write_save(&live, "GTASAsf2.b", b"two");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let first = read_save_set_index(&root, "main")
        .fixture("index")
        .revisions
        .first()
        .expect("the first revision")
        .id
        .clone();
    write_save(&live, "GTASAsf1.b", b"one changed");
    fs::remove_file(live.join("GTASAsf2.b")).fixture("delete");
    write_save(&live, "GTASAsf3.b", b"three");
    let second =
        capture_save_set(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "second attempt",
        source: "session",
        make_active: true,
        options: CaptureOptions::default(),
    })
            .fixture("capture");
    let diff = diff_save_revisions(&root, "main", &first, &second.id).fixture("diff");
    assert_eq!(diff.files.added, 1);
    assert_eq!(diff.files.removed, 1);
    assert_eq!(diff.files.changed, 1);
    assert_eq!(diff.files.unchanged, 0);
    let root_diff = diff.roots.first().expect("the first root");
    assert_eq!(root_diff.label, "saves");
    assert_eq!(root_diff.added.first().expect("one added file").path, "GTASAsf3.b");
    assert_eq!(root_diff.removed.first().expect("one removed file").path, "GTASAsf2.b");
    let changed = root_diff.changed.first().expect("one changed file");
    assert_eq!(changed.path, "GTASAsf1.b");
    assert_ne!(changed.from_sha256, changed.to_sha256);

    let same = diff_save_revisions(&root, "main", &second.id, &second.id).fixture("self diff");
    assert_eq!(same.files.added + same.files.removed + same.files.changed, 0);
    assert_eq!(same.files.unchanged, SAMPLE_FILE_COUNT);
    fs::remove_dir_all(&root).fixture("remove fixture");
}
