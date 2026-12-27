//! Several writers of one save set at the same time.

use super::*;
use super::super::set_lock::SetLock;
use std::time::Duration;

/// What eight writers added is all in the index, each after the one before it.
#[test]
fn no_revision_is_lost_when_many_are_captured_at_once()
{
    let root = fixture();
    let saves = root.join("live");
    fs::create_dir_all(&saves).fixture("create the save folder");
    fs::write(saves.join("game.b"), b"start").fixture("write a save");
    let folder = [SaveRootSource { label: "saves", path: &saves }];
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&folder)).fixture("create the set");
    std::thread::scope(|scope| {
        for writer in 0..8
        {
            let (root, folder) = (&root, &folder);
            scope.spawn(move || {
                capture_save_set(CaptureRequest {
                    game_root: root,
                    name: "main",
                    roots: folder,
                    reason: &format!("writer {writer}"),
                    source: "live",
                    make_active: true,
                    options: CaptureOptions::default(),
                })
                .fixture("capture the saves");
            });
        }
    });
    let index = read_save_set_index(&root, "main").fixture("read the set");
    assert_eq!(index.revisions.len(), 9, "the first and one of each writer");
    for (before, after) in index.revisions.iter().zip(index.revisions.iter().skip(1))
    {
        assert_eq!(after.parent.as_deref(), Some(before.id.as_str()), "each goes on from the one before");
    }
    assert_eq!(index.active, index.revisions.last().map(|revision| return revision.id.clone()));
    fs::remove_dir_all(&root).fixture("remove the fixture");
}

#[test]
fn a_writer_that_waits_too_long_says_so_and_the_lock_ends_with_its_holder()
{
    let root = fixture();
    let held = SetLock::wait_for(&root, "main").fixture("the first writer");
    let refused = SetLock::wait(&root, "main", Duration::from_millis(50)).expect_err("the set is held");
    assert!(refused.to_string().contains("another window or command is changing save set `main`"), "{refused}");
    SetLock::wait(&root, "other", Duration::ZERO).fixture("another set is free");
    drop(held);
    SetLock::wait(&root, "main", Duration::ZERO).fixture("the set is free again");
    fs::remove_dir_all(&root).fixture("remove the fixture");
}
