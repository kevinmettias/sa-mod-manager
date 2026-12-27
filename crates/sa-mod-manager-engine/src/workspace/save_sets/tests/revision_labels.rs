//! Manual revision labels and tags, which do not follow a branch.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn revision_labels_are_user_metadata_and_do_not_follow_branches()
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
    let revision = index.active.clone().fixture("active");
    let labelled = label_save_revision(
        &SaveRevisionTarget {
            game_root: &root,
            set: "main",
            revision_id: &revision,
        },
        &RevisionLabel {
            label: Some("Before Mission 12"),
            tags: &["mission".to_string(), "checkpoint".to_string()],
            clear: false,
        },
    )
    .fixture("label");
    assert_eq!(labelled.label.as_deref(), Some("Before Mission 12"));
    assert_eq!(labelled.tags, vec!["mission", "checkpoint"]);
    branch_save_set(BranchSaveSet {
        game_root: &root,
        from: "main",
        revision: &revision,
        new_name: "branch",
        description: None,
    })
    .fixture("branch");
    let branch = read_save_set_index(&root, "branch").fixture("branch index");
    let branched = branch.revisions.first().expect("the branch's first revision");
    assert!(branched.label.is_none());
    assert!(branched.tags.is_empty());
    let cleared = label_save_revision(
        &SaveRevisionTarget {
            game_root: &root,
            set: "main",
            revision_id: &revision,
        },
        &RevisionLabel {
            label: None,
            tags: &[],
            clear: true,
        },
    )
    .fixture("clear");
    assert!(cleared.label.is_none());
    assert!(cleared.tags.is_empty());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_kept_revision_can_be_made_the_sets_starting_point_again()
{
    // A crashed GTA IV session's autosave was kept as a revision but the set
    // moved past it; the only way back was editing the set's index by hand.
    let root = fixture();
    let live = root.join("live");
    write_save(&live, "GTASAsf1.b", b"old");
    let roots = [SaveRootSource {
        label: "saves",
        path: &live,
    }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create");
    let first = read_save_set_index(&root, "main").fixture("index").active.fixture("active");
    write_save(&live, "GTASAsf1.b", b"newer");
    let captured = capture_save_set(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "test",
        source: "session",
        make_active: true,
        options: CaptureOptions::default(),
    })
    .fixture("capture");
    assert_ne!(captured.id, first);
    let target = |revision_id| SaveRevisionTarget { game_root: &root, set: "main", revision_id };

    let activated = activate_save_revision(&target(&first)).fixture("activate");

    assert_eq!(activated.id, first);
    assert_eq!(read_save_set_index(&root, "main").fixture("index").active.as_deref(), Some(first.as_str()));
    let missing = activate_save_revision(&target("no-such-revision")).expect_err("an unknown revision");
    assert!(format!("{missing}").contains("has no revision"), "{missing}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_machine_state_revision_cannot_become_the_starting_point()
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
    let imported = import_save_revision(ImportSaveRevision {
        game_root: &root,
        save_set: "main",
        source_root: &snapshot,
        reason: "emulator state",
        source_label: "emulator",
        label: None,
        tags: &[],
        provider: Some("emulator"),
        format: Some("pcsx2"),
        make_active: false,
    })
    .fixture("import");

    let error = activate_save_revision(&SaveRevisionTarget { game_root: &root, set: "main", revision_id: &imported.id })
        .expect_err("machine state is not a save folder's contents");

    assert!(format!("{error}").contains("does not represent save files"), "{error}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
