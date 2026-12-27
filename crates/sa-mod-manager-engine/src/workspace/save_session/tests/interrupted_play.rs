//! Saves written around sessions that broke off, and folders, sets and installs that are gone: nothing is lost, and
//! nothing else is held up.

use crate::prelude::FixtureValue;
use super::super::super::save_sets::{NewSaveSetSource, SaveRevisionTarget, activate_save_revision, create_save_set, save_sets_root};
use super::super::put_back::{LaterSaves, put_saves_back};
use super::folder_holder::{SAVE, begin, folder_with_sets, leave_open, play, read, revisions, source};
use super::*;

/// A folder with the player's own save, and a set `fresh` without any.
fn own_save_and_fresh_set() -> (PathBuf, PathBuf)
{
    let (root, live) = folder_with_sets(&[]);
    fs::write(live.join(SAVE), "own").fixture("the player's own save");
    create_save_set(&root, "fresh", None, NewSaveSetSource::Empty(&[source(&live)])).fixture("create fresh");
    return (root, live);
}

#[test]
fn a_save_written_while_a_session_ends_does_not_replace_the_players_own()
{
    let (root, live) = own_save_and_fresh_set();
    let session = begin(&root, &live, "fresh", None).fixture("begin");
    // The session has captured what the game saved. Then a cloud client writes.
    fs::write(live.join(SAVE), "edited").fixture("a late write");

    let done = put_saves_back(&root, &session, LaterSaves::Yield).fixture("put the saves back");
    assert_eq!(read(&live), "own");
    assert_eq!(done.later, [SAVE]);
    let kept = revisions(&root, "fresh");
    assert_eq!(kept.last().map(String::as_str), Some("edited"), "kept, and not gone on from: {kept:?}");

    put_saves_back(&root, &session, LaterSaves::Yield).fixture("once more");
    assert_eq!(revisions(&root, "fresh"), kept, "kept once");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn play_over_a_swap_cut_short_leaves_the_players_own_save_within_reach()
{
    let (root, live) = own_save_and_fresh_set();
    let session = begin(&root, &live, "fresh", None).fixture("begin");
    leave_open(&root, &session, "prepared");
    fs::write(live.join(SAVE), "played on").fixture("play without the manager");

    let report = recover_save_sessions(&root).fixture("recover").pop().fixture("a report");
    assert!(report.finished && report.live_restored, "{report:?}");
    assert_eq!(read(&live), "played on", "what was played last stays");
    let left = session_directory(&root, &session.session_id).join("left").join("0");
    assert_eq!(read(&left), "own");
    assert!(report.notes.iter().any(|note| return note.contains(&left.display().to_string())), "{report:?}");
    assert!(revisions(&root, "fresh").contains(&"played on".to_string()));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn play_over_a_swap_cut_short_is_kept_with_both_sets()
{
    let (root, live) = folder_with_sets(&["cheats", "main"]);
    play(&root, &live, "cheats", Some("two"));
    let session = begin(&root, &live, "main", None).fixture("begin");
    leave_open(&root, &session, "prepared");
    fs::write(live.join(SAVE), "played on").fixture("play without the manager");

    play(&root, &live, "main", None);
    assert!(revisions(&root, "cheats").contains(&"played on*".to_string()), "the folder was that set's");
    assert!(revisions(&root, "main").contains(&"played on".to_string()), "but it may be this one's play");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_session_whose_folder_cannot_be_reached_waits_and_blocks_nothing_else()
{
    let (root, live) = own_save_and_fresh_set();
    let other = root.join("other");
    fs::create_dir_all(&other).fixture("another save folder");
    fs::write(other.join(SAVE), "start").fixture("its save");
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&[source(&other)])).fixture("create main");
    let session = begin(&root, &live, "fresh", None).fixture("begin");
    fs::write(live.join(SAVE), "one").fixture("the game saves");
    leave_open(&root, &session, "materialized");
    let away = unplug(&live);

    assert_eq!(revisions(&root, "main"), ["start*"], "a set of another folder has no part in this");
    assert_eq!(play(&root, &other, "main", Some("two")), "start");
    let refused = begin(&root, &live, "fresh", None).expect_err("its own folder is not there");
    assert!(refused.to_string().contains("cannot be reached"), "{refused}");
    assert_eq!(read_session(&root, &session.session_id).fixture("read").state, "materialized");

    plug_in(&live, &away);
    assert_eq!(play(&root, &live, "fresh", None), "one", "the progress is the set's");
    assert_eq!(read(&live), "own", "and the player's own save is back");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_session_whose_set_is_damaged_does_not_stop_another_set()
{
    let (root, live) = folder_with_sets(&["main", "cheats"]);
    let session = begin(&root, &live, "main", None).fixture("begin");
    fs::write(live.join(SAVE), "one").fixture("the game saves");
    leave_open(&root, &session, "materialized");
    fs::write(save_sets_root(&root).join("main").join("index.json"), b"{").fixture("damage the set");

    assert_eq!(play(&root, &live, "cheats", None), "start");
    let kept = revisions(&root, "cheats");
    assert!(kept.contains(&"one".to_string()), "the progress is not lost: {kept:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Change the record of the one folder in use, as another install writes it.
fn change_record(root: &Path, change: impl Fn(&mut serde_json::Value))
{
    let records = fs::read_dir(state_directory(root).join("save-folders")).fixture("records");
    for path in records.flatten().map(|entry| return entry.path())
    {
        let mut record: serde_json::Value = serde_json::from_slice(&fs::read(&path).fixture("read")).fixture("parse");
        change(&mut record);
        fs::write(&path, record.to_string()).fixture("write the record");
    }
}

#[test]
fn saves_of_an_install_that_is_gone_are_kept_and_not_gone_on_from()
{
    let (root, live) = folder_with_sets(&["main", "theirs"]);
    play(&root, &live, "theirs", Some("two"));
    fs::remove_dir_all(save_sets_root(&root).join("theirs")).fixture("the set is the other install's");
    let gone = root.join("gone");
    change_record(&root, |record| record["game_root"] = gone.display().to_string().into());

    assert_eq!(play(&root, &live, "main", None), "start");
    let kept = revisions(&root, "main");
    assert!(kept.contains(&"two".to_string()), "{kept:?}");
    assert!(!gone.exists(), "nothing is made in its place");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_install_that_comes_back_leaves_the_play_of_another_alone()
{
    let (root, live) = folder_with_sets(&["main"]);
    let session = begin(&root, &live, "main", None).fixture("begin");
    fs::write(live.join(SAVE), "one").fixture("the game saves");
    leave_open(&root, &session, "materialized");
    // Another install took the folder over meanwhile, and played there.
    fs::remove_dir_all(state_directory(&root).join("save-root-locks")).fixture("it took the lock over");
    fs::write(live.join(SAVE), "two").fixture("its save");
    let other = root.join("other-install");
    change_record(&root, |record| record["recorded_by"] = other.display().to_string().into());

    let report = recover_save_sessions(&root).fixture("recover").pop().fixture("a report");
    assert!(report.finished && !report.live_restored, "{report:?}");
    assert_eq!(read(&live), "two");
    assert_eq!(revisions(&root, "main"), ["start*"]);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_moved_folder_stays_with_the_set_played_there_and_not_with_its_copy()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    create_save_set(&root, "cheats", None, NewSaveSetSource::Live(&[source(&live)])).fixture("copy main");
    let moved = root.join("moved");
    fs::rename(&live, &moved).fixture("the folder is moved");
    fs::write(moved.join(SAVE), "played on").fixture("play without the manager");

    assert_eq!(play(&root, &moved, "main", None), "played on");
    assert_eq!(revisions(&root, "cheats"), ["one*"]);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_renamed_set_keeps_its_folder()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    let sets = save_sets_root(&root);
    fs::rename(sets.join("main"), sets.join("story")).fixture("rename the set by hand");
    fs::write(live.join(SAVE), "played on").fixture("play without the manager");

    assert_eq!(play(&root, &live, "story", Some("two")), "played on");
    assert_eq!(read(&live), "two", "the session leaves its saves there");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_activated_revision_is_what_the_next_session_begins_from()
{
    let (root, live) = folder_with_sets(&["main"]);
    let start = read_save_set_index(&root, "main").fixture("index").active.fixture("active");
    play(&root, &live, "main", Some("one"));
    fs::write(live.join(SAVE), "played on").fixture("play without the manager");

    activate_save_revision(&SaveRevisionTarget { game_root: &root, set: "main", revision_id: &start }).fixture("activate");
    assert!(revisions(&root, "main").contains(&"played on".to_string()), "the play is kept first");
    assert_eq!(play(&root, &live, "main", None), "start");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Take a folder away so that it cannot be made again either, as a drive that
/// is not connected. Returns where it is.
fn unplug(folder: &Path) -> PathBuf
{
    let away = folder.with_extension("away");
    fs::rename(folder, &away).fixture("the folder goes away");
    fs::write(folder, b"").fixture("and cannot be made again");
    return away;
}

fn plug_in(folder: &Path, away: &Path)
{
    fs::remove_file(folder).fixture("the folder");
    fs::rename(away, folder).fixture("comes back");
}

#[test]
fn progress_that_waited_for_its_folder_does_not_replace_newer_progress()
{
    let (root, live) = folder_with_sets(&["main"]);
    let session = begin(&root, &live, "main", None).fixture("begin");
    fs::write(live.join(SAVE), "one").fixture("the game saves");
    leave_open(&root, &session, "materialized");
    let away = unplug(&live);
    let other = root.join("other");
    assert_eq!(play(&root, &other, "main", Some("two")), "start");
    plug_in(&live, &away);

    assert_eq!(play(&root, &other, "main", None), "two", "the set goes on from what was played last");
    assert!(revisions(&root, "main").contains(&"one".to_string()), "and keeps the other");
    assert_eq!(play(&root, &live, "main", None), "two", "in every folder");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_set_made_from_a_removed_one_does_not_take_its_play()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    create_save_set(&root, "cheats", None, NewSaveSetSource::Live(&[source(&live)])).fixture("copy main");
    play(&root, &live, "cheats", Some("two"));
    play(&root, &live, "main", None);
    fs::remove_dir_all(save_sets_root(&root).join("main")).fixture("remove main");
    fs::write(live.join(SAVE), "played on").fixture("play without the manager");

    assert_eq!(play(&root, &live, "cheats", None), "two");
    assert_eq!(read(&live), "played on", "saves no set holds come back");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn saves_in_another_folder_are_not_a_set_whose_folder_is_unplugged()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    unplug(&live);
    let other = root.join("other");
    fs::create_dir_all(&other).fixture("another save folder");
    fs::write(other.join(SAVE), "own").fixture("the player's own save");

    assert_eq!(play(&root, &other, "main", Some("two")), "one");
    assert_eq!(read(&other), "own");
    assert!(!revisions(&root, "main").iter().any(|revision| return revision.starts_with("own")));
    fs::remove_dir_all(&root).fixture("remove fixture");
}
