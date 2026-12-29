//! The saves a profile's save set lists, and the history they make: how it dates the
//! ones without a file time, and which save came before another.

use crate::prelude::{FixtureValue, state_directory};
use crate::workspace::save_sets::{
    CaptureOptions, CaptureRequest, NewSaveSetSource, SaveRootSource, capture_save_set, create_save_set,
    read_save_set_index, write_save_set_index,
};
use crate::workspace::save_session::{BeginSaveSession, LiveSaves, begin_save_session, end_save_session};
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
fn a_set_tells_edits_that_were_taken_back_and_where_it_went_back_to()
{
    use crate::workspace::save_editing::taking_back::last_edit;
    use crate::workspace::save_sets::{SaveRevisionTarget, SetSave, activate_save_revision};

    let root = played_game("set-history-taken-back");
    let newest = |root: &Path| -> SetSave {
        let set = history(root);
        let active = set.active().fixture("the revision to play");
        return active.saves.iter().find(|save| return save.save.file == THIRD).fixture("the newest save").save.clone();
    };
    let written = |root: &Path| {
        let history = timeline(root);
        return history.kept_at(&SavePlace::InSet(newest(root))).map(|kept| return kept.written_unix);
    };
    // The fixture saved into the folder itself, as a game started without the manager does.
    crate::workspace::save_session::keep_play_before_moving(&root, "main").fixture("keep what was played");
    let before = written(&root);
    for (edited, reason) in [("rich", "edited: cash"), ("healthy", "edited: health"), ("rich", "edited: cash")]
    {
        newest(&root).replace(THIRD, edited.as_bytes(), reason).fixture("edit the save");
    }
    let mut taken_back = Vec::new();
    loop
    {
        let place = SavePlace::InSet(newest(&root));
        let (bytes, edit) = last_edit(&place).fixture("read the edit");
        let Some(edit) = edit else
        {
            break;
        };
        assert!(taken_back.len() < 9, "it goes round in circles: {taken_back:?}");
        edit.take_back(&place, &bytes, None).fixture("take it back");
        taken_back.push(edit.what().to_string());
    }
    assert_eq!(taken_back, ["cash", "health", "cash"]);
    let place = SavePlace::InSet(newest(&root));
    assert_eq!(place.read().fixture("read the save"), THIRD.as_bytes());
    assert_eq!(written(&root), before, "it has the time the game saved at");
    let told = timeline(&root);
    let kept: Vec<(bool, bool)> = told.saves().iter().map(|kept| return (kept.is_edited, kept.is_taken_back)).collect();
    assert_eq!(kept.iter().filter(|(is_edited, _)| return *is_edited).count(), 2);
    assert!(kept.iter().all(|(is_edited, is_taken_back)| return is_edited == is_taken_back), "{kept:?}");
    assert!(told.went_back().is_empty(), "each step followed the one before");

    let first = read_save_set_index(&root, "main").fixture("index").revisions.first().fixture("a revision").id.clone();
    let target = SaveRevisionTarget { game_root: &root, set: "main", revision_id: &first };
    activate_save_revision(&target).fixture("go back to the first revision");
    let live = root.join("live");
    fs::write(live.join(SECOND), b"another way").fixture("save");
    let roots = [SaveRootSource { label: "saves", path: &live }];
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
    assert_eq!(timeline(&root).went_back().len(), 1);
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

/// The game runs, and what is saved in it is only in its own folder until it ends.
#[test]
fn what_is_saved_while_the_game_runs_is_there_at_once_and_once_only()
{
    const NOW: &str = "_1000000000000000000000121426130000.bbsave";
    let root = played_game("set-history-in-play");
    forget_times(&root);
    let live = root.join("live");
    let roots = [SaveRootSource { label: "saves", path: &live }];
    let session = begin_save_session(BeginSaveSession {
        game_root: &root,
        save_set: "main",
        revision: None,
        profile: "played",
        adapter: None,
        backend: "environment",
        roots: &roots,
        accept_external: true,
        allow_cloud: true,
    })
    .fixture("the game starts");
    let told = || return names(&root).into_iter().map(|(name, _)| return name).collect::<Vec<_>>();
    assert_eq!(told(), [FIRST, SECOND, THIRD], "the saves that were put into the folder are those of the set");
    fs::write(live.join(NOW), b"played on").fixture("the game saves");
    assert_eq!(told(), [FIRST, SECOND, THIRD, NOW]);
    let now = timeline(&root);
    assert_eq!(now.saves().last().map(|kept| return kept.place.clone()), Some(SavePlace::File(live.join(NOW))));
    assert_eq!(history(&root).revisions.len(), 3, "the set itself has it once the game has ended");
    end_save_session(&root, Some(&session.session_id), LiveSaves::Auto).fixture("the game ends");
    assert_eq!(told(), [FIRST, SECOND, THIRD, NOW]);
    assert!(matches!(timeline(&root).saves().last().map(|kept| return &kept.place), Some(SavePlace::InSet(_))));
    fs::remove_dir_all(&root).fixture("remove the fixture");
}
