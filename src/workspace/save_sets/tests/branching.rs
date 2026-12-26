//! Branching a set from a revision and reporting changes made outside the manager.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn branches_a_revision_and_reports_external_differences()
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
    branch_save_set(BranchSaveSet {
        game_root: &root,
        from: "main",
        revision: &revision,
        new_name: "branch",
        description: None,
    })
    .fixture("branch");
    let branch = read_save_set_index(&root, "branch").fixture("branch index");
    assert_eq!(branch.revisions.len(), 1);
    let branched = branch.revisions.first().expect("the branch's one revision");
    assert_eq!(branched.source, "branch");
    assert_eq!(branched.parent.as_deref(), Some(revision.as_str()));

    write_save(&live, "GTASAsf1.b", b"changed-outside");
    write_save(&live, "GTASAsf9.b", b"new-outside");
    let expected = index.last_live.fixture("last live");
    let actual = manifest_for_roots(&root, &roots).fixture("actual");
    let differences = manifest_differences(&expected, &actual);
    assert!(differences.iter().any(|line| line.contains("changed outside")));
    assert!(differences.iter().any(|line| line.contains("added outside")));
    fs::remove_dir_all(&root).fixture("remove fixture");
}
