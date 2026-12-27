//! The saves a profile's save set lists, and the history they make: how it dates the
//! ones without a file time, and which save came before another.

use crate::prelude::{FixtureValue, state_directory};
use crate::workspace::save_sets::{
    CaptureOptions, CaptureRequest, NewSaveSetSource, SaveRootSource, capture_save_set, create_save_set,
    read_save_set_index, write_save_set_index,
};
use super::super::save_history::{HistorySource, SaveHistory, play_history};
use super::super::set_history::{SetHistory, profile_set_history};
use super::*;

/// The names of Saints Row 2 hold the day and time of the save at their end.
const FIRST: &str = "_1000000000000000000000121426100000.bbsave";
const SECOND: &str = "_1000000000000000000000121426110000.bbsave";
const THIRD: &str = "_1000000000000000000000121426120000.bbsave";

/// A game whose profile plays the set `main`, with a session after each save.
/// The one after the second save saved nothing.
fn played_game(name: &str) -> PathBuf
{
    let root = crate::test_support::test_fixture_root(name);
    let live = root.join("live");
    let profiles = state_directory(&root).join("profiles");
    for folder in [&live, &profiles]
    {
        fs::create_dir_all(folder).fixture("create a folder");
    }
    fs::write(root.join("SR2_pc.exe"), b"exe").fixture("write the executable");
    let profile = serde_json::json!({
        "version": 1, "name": "played", "game_root": root.display().to_string(), "mods": [], "save_set": "main",
    });
    fs::write(profiles.join("played.json"), profile.to_string()).fixture("write the profile");
    let roots = [SaveRootSource { label: "saves", path: &live }];
    fs::write(live.join(FIRST), b"first").fixture("save");
    create_save_set(&root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create the set");
    for save in [Some(SECOND), None, Some(THIRD)]
    {
        if let Some(save) = save
        {
            fs::write(live.join(save), save).fixture("save");
        }
        fs::write(live.join("steam.vdf"), format!("{save:?}")).fixture("a file that is no save");
        capture_save_set(CaptureRequest {
            game_root: &root,
            name: "main",
            roots: &roots,
            reason: "session",
            source: "session",
            make_active: true,
            options: CaptureOptions::default(),
        })
        .fixture("capture");
    }
    return root;
}

/// Take the file times away, as in sets made before they were recorded, and
/// date the revisions a minute apart.
fn forget_times(root: &Path)
{
    let mut index = read_save_set_index(root, "main").fixture("index");
    for (minute, revision) in index.revisions.iter_mut().enumerate()
    {
        revision.captured_unix = u64::try_from(minute).unwrap_or(0).saturating_add(1).saturating_mul(60);
        for file in revision.roots.iter_mut().flat_map(|root| return root.files.iter_mut())
        {
            file.mtime_unix_nanos = None;
        }
    }
    write_save_set_index(root, &index).fixture("write the index");
}

fn history(root: &Path) -> SetHistory
{
    return profile_set_history(root, "played").fixture("read the history").fixture("the profile has a set");
}

#[test]
fn a_session_without_a_save_is_not_listed_again()
{
    let root = played_game("set-history-listing");
    let history = history(&root);
    let counts: Vec<usize> = history.revisions.iter().map(|revision| return revision.saves.len()).collect();
    assert_eq!(counts, [3, 2, 1], "the newest first, and none for the session without a save");
    let active = history.active().fixture("the revision to play");
    assert_eq!(active.saves.first().map(|save| return save.save.file_name()), Some(THIRD));
    assert_eq!(history.others().count(), 2);
    assert!(profile_set_history(&root, "nobody").fixture("no such profile").is_none());
    fs::remove_dir_all(&root).fixture("remove the fixture");
}

#[test]
fn the_order_is_known_where_no_file_times_were_recorded()
{
    let root = played_game("set-history-before");
    forget_times(&root);
    let history = timeline(&root);
    let dated: Vec<(String, u64)> =
        history.saves().iter().map(|kept| return (kept.place.file_name(), kept.written_unix)).collect();
    let expected = [(FIRST, 60), (SECOND, 120), (THIRD, 240)].map(|(name, unix)| return (name.to_string(), unix));
    assert_eq!(dated, expected, "each by the first revision that has it");
    let set = self::history(&root);
    let shown = set.active().and_then(|revision| return revision.saves.first()).fixture("the save to play");
    let shown = SavePlace::InSet(shown.save.clone());
    let first = &history.saves().first().fixture("the first save").place;
    assert!(history.comes_after(&shown, first));
    assert!(!history.comes_after(first, &shown));
    assert!(!history.comes_after(&shown, &shown));
    fs::remove_dir_all(&root).fixture("remove the fixture");
}

fn timeline(root: &Path) -> SaveHistory
{
    let history = play_history(root, "played").fixture("read the history").fixture("the profile has saves");
    assert_eq!(history.source, HistorySource::Set("main".to_string()));
    return history;
}

/// The names in the set's timeline, and which of them an edit made.
fn names(root: &Path) -> Vec<(String, bool)>
{
    return timeline(root).saves().iter().map(|kept| return (kept.place.file_name(), kept.is_edited)).collect();
}

#[test]
fn the_timeline_has_every_save_once_and_marks_the_edited_one()
{
    let root = played_game("set-history-timeline");
    forget_times(&root);
    let played = [FIRST, SECOND, THIRD].map(|name| return (name.to_string(), false));
    assert_eq!(names(&root), played, "the oldest first, though later revisions hold the earlier saves too");

    let live = root.join("live");
    fs::write(live.join(THIRD), b"edited in the manager").fixture("edit the save");
    let roots = [SaveRootSource { label: "saves", path: &live }];
    capture_save_set(CaptureRequest {
        game_root: &root,
        name: "main",
        roots: &roots,
        reason: "edited cash",
        source: "edited",
        make_active: true,
        options: CaptureOptions::default(),
    })
    .fixture("capture the edit");
    let mut expected = played.to_vec();
    expected.push((THIRD.to_string(), true));
    assert_eq!(names(&root), expected);
    fs::remove_dir_all(&root).fixture("remove the fixture");
}

#[test]
fn saves_with_one_time_come_in_the_games_own_order()
{
    let root = played_game("set-history-one-time");
    forget_times(&root);
    let mut index = read_save_set_index(&root, "main").fixture("index");
    for revision in &mut index.revisions
    {
        revision.captured_unix = 60;
    }
    write_save_set_index(&root, &index).fixture("write the index");
    assert_eq!(names(&root), [FIRST, SECOND, THIRD].map(|name| return (name.to_string(), false)));
    fs::remove_dir_all(&root).fixture("remove the fixture");
}
