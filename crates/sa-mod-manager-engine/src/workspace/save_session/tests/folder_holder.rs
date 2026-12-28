//! Which set the saves in a folder belong to, across sessions, edits made without the manager, and launches that failed.

use crate::prelude::FixtureValue;
use super::super::super::save_sets::{NewSaveSetSource, create_save_set, save_sets_root};
use super::*;

pub(super) const SAVE: &str = "SGTA404";

/// A game folder whose save folder holds one GTA IV save, and the sets named,
/// each created from it.
pub(super) fn folder_with_sets(sets: &[&str]) -> (PathBuf, PathBuf)
{
    let SessionFixture { root, live } = fixture();
    fs::remove_file(live.join("GTASAsf1.b")).fixture("remove the San Andreas save");
    fs::write(live.join(SAVE), b"start").fixture("a GTA IV save");
    for set in sets
    {
        create_save_set(&root, set, None, NewSaveSetSource::Live(&[source(&live)])).fixture("create set");
    }
    return (root, live);
}

pub(super) fn source(folder: &Path) -> SaveRootSource<'_>
{
    return SaveRootSource { label: "saves", path: folder };
}

pub(super) fn begin(root: &Path, live: &Path, set: &str, revision: Option<&str>) -> Result<SaveSession, AppError>
{
    return begin_save_session(BeginSaveSession {
        game_root: root,
        save_set: set,
        revision,
        profile: "p",
        adapter: Some("gta-iv"),
        backend: "environment",
        roots: &[source(live)],
        accept_external: revision.is_some(),
        allow_cloud: true,
    });
}

/// One session of `set` in which the game leaves `progress` in the save, or
/// changes nothing. Returns what the save held when the game started.
pub(super) fn play(root: &Path, live: &Path, set: &str, progress: Option<&str>) -> String
{
    let session = begin(root, live, set, None).fixture("begin");
    let started = read(live);
    if let Some(progress) = progress
    {
        fs::write(live.join(SAVE), progress).fixture("the game saves");
    }
    end_save_session(root, Some(&session.session_id), LiveSaves::Auto).fixture("end");
    return started;
}

pub(super) fn read(live: &Path) -> String
{
    return fs::read_to_string(live.join(SAVE)).unwrap_or_else(|_| return "no save".to_string());
}

/// The saves of every revision of `set`, oldest first, the active one marked.
pub(super) fn revisions(root: &Path, set: &str) -> Vec<String>
{
    let index = read_save_set_index(root, set).fixture("index");
    let hashes: Vec<(String, &str)> = ["start", "one", "two", "played on", "edited", "own"]
        .iter()
        .map(|text| return (super::super::super::content_identity::sha256_bytes(text.as_bytes()), *text))
        .collect();
    return index
        .revisions
        .iter()
        .map(|revision| {
            let mut files = revision.roots.iter().flat_map(|root| return root.files.iter());
            let text = files
                .find_map(|file| return hashes.iter().find(|(hash, _)| return *hash == file.sha256))
                .map_or("other", |(_, text)| return *text);
            let mark = if index.active.as_deref() == Some(revision.id.as_str()) { "*" } else { "" };
            return format!("{text}{mark}");
        })
        .collect();
}

#[cfg(windows)]
#[test]
fn play_after_a_launch_that_failed_stays_with_the_set_that_holds_the_folder()
{
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let (root, live) = folder_with_sets(&["main", "cheats"]);
    play(&root, &live, "cheats", Some("two"));
    play(&root, &live, "main", Some("one"));
    // Another program holds the save open, so the swap to `cheats` fails.
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(live.join(SAVE))
        .fixture("hold the save");
    begin(&root, &live, "cheats", None).expect_err("the swap fails");
    drop(held);
    assert_eq!(read(&live), "one", "the folder is as it was");
    assert!(active_session(&root).is_none(), "and nothing is left to recover");
    fs::write(live.join(SAVE), "played on").fixture("play without the manager");

    assert_eq!(play(&root, &live, "main", None), "played on");
    assert_eq!(play(&root, &live, "cheats", None), "two");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// A session of `main` left in `state`, as a crash leaves it, by a manager
/// that is gone.
pub(super) fn leave_open(root: &Path, session: &SaveSession, state: &str)
{
    let mut record = read_session(root, &session.session_id).fixture("read");
    record.state = state.to_string();
    record.given_up = true;
    write_session(root, &record).fixture("leave the session open");
}

#[test]
fn play_after_a_swap_cut_short_is_not_replaced()
{
    let (root, live) = folder_with_sets(&["main"]);
    let session = begin(&root, &live, "main", None).fixture("begin");
    leave_open(&root, &session, "restore-failed");
    fs::write(live.join(SAVE), "played on").fixture("play without the manager");
    fs::write(live.join("SGTA405"), "a new slot").fixture("in a new slot too");

    assert_eq!(play(&root, &live, "main", None), "played on");
    assert!(live.join("SGTA405").is_file());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn play_after_a_session_that_was_not_finalized_is_its_sets()
{
    let (root, live) = folder_with_sets(&["cheats", "main"]);
    play(&root, &live, "cheats", Some("two"));
    let session = begin(&root, &live, "main", None).fixture("begin");
    fs::write(live.join(SAVE), "one").fixture("the game saves");
    let captured = super::super::super::save_sets::capture_save_set(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &[source(&live)],
        reason: "managed session end",
        source: "session",
        make_active: true,
        options: CaptureOptions::default(),
    })
    .fixture("capture");
    let mut record = read_session(&root, &session.session_id).fixture("read");
    record.revisions.result = Some(captured.id);
    write_session(&root, &record).fixture("captured, then killed");
    leave_open(&root, &session, "captured");
    fs::write(live.join(SAVE), "played on").fixture("play without the manager");

    assert_eq!(play(&root, &live, "cheats", None), "two");
    assert_eq!(play(&root, &live, "main", None), "played on");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_killed_session_whose_folder_is_gone_keeps_the_sets_saves()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    let session = begin(&root, &live, "main", None).fixture("begin");
    leave_open(&root, &session, "materialized");
    fs::remove_dir_all(&live).fixture("the folder is gone");

    assert_eq!(play(&root, &live, "main", None), "one");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_session_whose_folder_is_emptied_leaves_the_set_as_it_was()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    let session = begin(&root, &live, "main", None).fixture("begin");
    fs::remove_file(live.join(SAVE)).fixture("the saves are gone");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end");

    assert_eq!(play(&root, &live, "main", None), "one");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_moved_save_folder_stays_with_its_set()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    let moved = root.join("moved");
    fs::rename(&live, &moved).fixture("the folder is moved");
    fs::write(moved.join(SAVE), "edited").fixture("play without the manager");

    assert_eq!(play(&root, &moved, "main", Some("two")), "edited");
    assert_eq!(read(&moved), "two", "the session leaves its saves there");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_set_made_during_a_session_does_not_claim_the_players_own_saves()
{
    let (root, live) = folder_with_sets(&[]);
    fs::write(live.join(SAVE), "own").fixture("the player's own save");
    create_save_set(&root, "fresh", None, NewSaveSetSource::Empty(&[source(&live)])).fixture("create fresh");
    let session = begin(&root, &live, "fresh", None).fixture("begin");
    fs::write(live.join(SAVE), "one").fixture("the game saves");
    create_save_set(&root, "snap", None, NewSaveSetSource::Live(&[source(&live)])).fixture("create snap");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end");
    assert_eq!(read(&live), "own");
    fs::write(live.join(SAVE), "edited").fixture("play without the manager");

    assert_eq!(play(&root, &live, "fresh", None), "one");
    assert_eq!(read(&live), "edited", "the player's own saves come back");
    assert_eq!(revisions(&root, "snap"), ["one*"]);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_folder_used_together_with_another_is_not_taken_over_alone()
{
    let (root, live) = folder_with_sets(&["main"]);
    let second = root.join("second-folder");
    fs::create_dir_all(&second).fixture("second save folder");
    let both = [source(&live), SaveRootSource { label: "more", path: &second }];
    create_save_set(&root, "both", None, NewSaveSetSource::Empty(&both)).fixture("create both");
    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "both",
        revision: None,
        profile: "p",
        adapter: Some("gta-iv"),
        backend: "environment",
        roots: &both,
        accept_external: false,
        allow_cloud: true,
    })
    .fixture("begin");
    fs::write(live.join(SAVE), "two").fixture("the game saves");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Keep).fixture("end");

    assert_eq!(play(&root, &live, "main", None), "start", "main has its own save");
    assert_eq!(read(&live), "two", "and the other set's come back");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_damaged_set_does_not_stop_another_from_starting()
{
    let (root, live) = folder_with_sets(&["main", "cheats"]);
    play(&root, &live, "cheats", Some("two"));
    fs::write(live.join(SAVE), "edited").fixture("edit the save");
    fs::write(save_sets_root(&root).join("cheats").join("index.json"), b"{").fixture("damage the set");

    assert_eq!(play(&root, &live, "main", None), "start");
    let kept = revisions(&root, "main");
    assert!(kept.contains(&"edited".to_string()), "the edit is not lost: {kept:?}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_set_removed_during_its_session_is_made_again_from_the_folder()
{
    let (root, live) = folder_with_sets(&["main"]);
    let session = begin(&root, &live, "main", None).fixture("begin");
    fs::write(live.join(SAVE), "one").fixture("the game saves");
    leave_open(&root, &session, "materialized");
    fs::remove_dir_all(save_sets_root(&root).join("main")).fixture("remove the set");

    recover_save_sessions(&root).fixture("recover");
    assert!(active_session(&root).is_none());
    assert_eq!(play(&root, &live, "main", None), "one");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_empty_folder_belongs_to_the_first_set_played_there()
{
    let (root, live) = folder_with_sets(&[]);
    fs::remove_file(live.join(SAVE)).fixture("a game never played");
    create_save_set(&root, "fresh", None, NewSaveSetSource::Empty(&[source(&live)])).fixture("create fresh");
    play(&root, &live, "fresh", Some("one"));
    assert_eq!(read(&live), "one");
    fs::write(live.join(SAVE), "edited").fixture("play without the manager");
    assert_eq!(play(&root, &live, "FRESH", None), "edited", "also when the name is typed differently");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_session_another_manager_is_running_is_not_recovered()
{
    let (root, live) = folder_with_sets(&["main"]);
    let session = begin(&root, &live, "main", None).fixture("begin");
    // Runs until its input is closed.
    let (program, arguments) = if cfg!(windows) { ("cmd", vec!["/C", "set /p line="]) } else { ("cat", Vec::new()) };
    let mut other = std::process::Command::new(program)
        .args(arguments)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .fixture("another process");
    let mut record = read_session(&root, &session.session_id).fixture("read");
    record.owner_pid = Some(other.id());
    record.owner_pid_start = None;
    write_session(&root, &record).fixture("hand the session to it");
    let reports = recover_save_sessions(&root).fixture("recover");
    let is_open = active_session(&root).is_some();
    let is_played = record.is_in_play();
    drop(other.stdin.take());
    other.wait().fixture("the other process ends");
    assert!(is_open, "left to the manager that runs it");
    assert!(is_played && !record.is_in_play(), "interrupted only once that manager has gone");
    assert!(reports.iter().all(|report| return !report.live_restored && !report.notes.is_empty()));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_launch_that_could_not_keep_an_edit_keeps_it_the_next_time()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    fs::write(live.join(SAVE), "edited").fixture("edit the save");
    let revisions_folder = save_sets_root(&root).join("main").join("revisions");
    let aside = root.join("revisions-aside");
    fs::rename(&revisions_folder, &aside).fixture("move the revisions away");
    fs::write(&revisions_folder, b"in the way").fixture("nothing can be stored");
    begin(&root, &live, "main", None).expect_err("the edit cannot be kept");
    assert_eq!(read(&live), "edited", "so nothing is swapped");
    fs::remove_file(&revisions_folder).fixture("clear the way");
    fs::rename(&aside, &revisions_folder).fixture("put the revisions back");

    // The same process, as the window is, tries again.
    assert_eq!(play(&root, &live, "main", None), "edited");
    assert!(revisions(&root, "main").contains(&"edited".to_string()));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_set_made_from_another_sets_saves_does_not_take_the_folder()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    create_save_set(&root, "copy", None, NewSaveSetSource::Live(&[source(&live)])).fixture("create copy");
    fs::write(live.join(SAVE), "edited").fixture("edit the save");

    assert_eq!(play(&root, &live, "copy", None), "one", "the copy is of the save before the edit");
    assert_eq!(play(&root, &live, "main", None), "edited", "the edit is main's");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_edit_belongs_to_the_set_that_holds_that_folder()
{
    let (root, live) = folder_with_sets(&["main"]);
    let second = root.join("second-folder");
    fs::create_dir_all(&second).fixture("second save folder");
    fs::write(second.join(SAVE), b"own").fixture("its save");
    create_save_set(&root, "side", None, NewSaveSetSource::Live(&[source(&second)])).fixture("create side");
    play(&root, &second, "side", Some("two"));
    play(&root, &live, "main", Some("one"));
    fs::write(second.join(SAVE), "edited").fixture("edit in the second folder");

    assert_eq!(play(&root, &second, "main", None), "one", "main starts from its own save there");
    assert_eq!(play(&root, &second, "side", None), "edited");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn saves_recorded_by_an_earlier_version_keep_their_set()
{
    let (root, live) = folder_with_sets(&["main", "cheats"]);
    play(&root, &live, "main", Some("one"));
    play(&root, &live, "cheats", Some("two"));
    fs::remove_dir_all(state_directory(&root).join("save-folders")).fixture("an earlier version kept no record");
    fs::write(live.join(SAVE), "edited").fixture("edit the save");

    assert_eq!(play(&root, &live, "main", None), "one");
    assert_eq!(play(&root, &live, "cheats", None), "edited");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_launch_of_a_chosen_revision_leaves_the_set_in_place()
{
    let (root, live) = folder_with_sets(&["main"]);
    let first = read_save_set_index(&root, "main").fixture("index").active.fixture("active");
    play(&root, &live, "main", Some("one"));
    fs::write(live.join(SAVE), "edited").fixture("edit the save");

    let session = begin(&root, &live, "main", Some(&first)).fixture("begin the first revision");
    assert_eq!(read(&live), "start");
    fs::write(live.join(SAVE), "two").fixture("the game saves");
    let ended = end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("end");

    assert!(!ended.live_restored);
    assert_eq!(play(&root, &live, "main", None), "two");
    assert!(revisions(&root, "main").contains(&"edited".to_string()));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_emptied_save_folder_gets_the_sets_saves_back()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("one"));
    fs::remove_file(live.join(SAVE)).fixture("the saves are gone");
    assert_eq!(play(&root, &live, "main", None), "one");
    fs::remove_dir_all(&live).fixture("the folder is gone");
    assert_eq!(play(&root, &live, "main", None), "one");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_new_set_does_not_inherit_the_folder_of_a_removed_one()
{
    let (root, live) = folder_with_sets(&["main"]);
    play(&root, &live, "main", Some("own"));
    fs::remove_dir_all(save_sets_root(&root).join("main")).fixture("remove the set");
    create_save_set(&root, "main", None, NewSaveSetSource::Empty(&[source(&live)])).fixture("create it again");

    assert_eq!(play(&root, &live, "main", Some("one")), "no save");
    assert_eq!(read(&live), "own", "saves no set holds come back");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
