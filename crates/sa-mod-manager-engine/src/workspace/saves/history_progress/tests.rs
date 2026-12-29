//! A set with saves of two games, one that cannot be read, and an edited one.

use super::*;
use crate::capabilities::progress::{CategoryProgress, parse_progress};
use crate::prelude::{BTreeSet, PathBuf, fs};
use crate::workspace::save_sets::{ListedSetSave, SetSave};
use super::super::set_history::{SetHistory, SetRevisionSaves};
use std::ops::Range;

/// The checklist of a package's sample save.
fn sample(package: &str, file: &str) -> SaveReading
{
    let path = crate::test_support::repository_root().join("packages").join(package).join("fixtures").join(file);
    let bytes = fs::read(&path).expect("the package has a sample save");
    let nothing_beside = |_: &str| return Ok(None);
    let save = SaveToCheck { path: &path, bytes: &bytes, beside: &nothing_beside };
    let checklist = load_checklist(&save, Path::new("X:/no-such-game")).expect("it reads").expect("it has a checklist");
    return SaveReading {
        kind: ChecklistKind::of(&checklist),
        report: checklist.report(&ManualMarks::default()),
        progress: checklist.progress,
    };
}

/// The same save with one more item done, by its category and its number there.
fn with_done(mut reading: SaveReading, category: &str, index: usize) -> SaveReading
{
    let report = reading.report.categories.iter_mut().find(|report| return report.id == category).expect("the category");
    let state = report.item_states.get_mut(index).expect("the item");
    assert_eq!(*state, Some(false), "the sample has it open");
    *state = Some(true);
    report.done = report.done.saturating_add(1);
    report.missing = report.missing.saturating_sub(1);
    return reading;
}

fn listed(name: &str, written_unix: u64) -> ListedSetSave
{
    return ListedSetSave {
        save: SetSave {
            game_root: PathBuf::from("X:/no-such-game"),
            set: "main".to_string(),
            revision: format!("revision of {name}"),
            folder: "saves".to_string(),
            file: name.to_string(),
        },
        written_unix,
        bytes: 1,
        content: PathBuf::from(name),
    };
}

fn place(name: &str) -> SavePlace
{
    return SavePlace::InSet(listed(name, 0).save);
}

/// A set that holds each of these saves in a revision of its own.
fn history_of(saves: &[(&str, u64)], edited: &str) -> SaveHistory
{
    return history_with(saves, edited, &[], Vec::new());
}

fn history_with(saves: &[(&str, u64)], edited: &str, taken_back: &[&str], went_back: Vec<WentBack>) -> SaveHistory
{
    let revisions = saves.iter().rev().map(|(name, written_unix)| {
        return SetRevisionSaves {
            id: format!("revision of {name}"),
            captured_unix: *written_unix,
            reason: "session".to_string(),
            is_active: false,
            saves: vec![listed(name, *written_unix)],
        };
    });
    let set = SetHistory {
        set: "main".to_string(),
        revisions: revisions.collect(),
        edited: BTreeSet::from([PathBuf::from(edited)]),
        taken_back: taken_back.iter().map(PathBuf::from).collect(),
        went_back,
        in_play: Vec::new(),
    };
    return SaveHistory::of_set(&set, Path::new("X:/no-such-game"));
}

#[test]
fn each_save_says_what_was_done_since_the_one_before()
{
    let history =
        history_of(&[("first", 10), ("episode", 20), ("broken", 25), ("second", 30), ("third", 40)], "second");
    let latest = with_done(sample("gta-sa", "progress_fixture.b"), "tags", 50);
    let read = |kept: &KeptSave| {
        let sample = || return sample("gta-sa", "progress_fixture.b");
        return match kept.place.file_name().as_str()
        {
            "episode" => Ok(Arc::new(self::sample("saints-row-2", "progress_fixture.bbsave"))),
            "broken" => Err("the save is too short".to_string()),
            "first" => Ok(Arc::new(sample())),
            _ => Ok(Arc::new(with_done(sample(), "tags", 50))),
        };
    };
    let shown = ShownSave { place: None, reading: &latest };
    let progress = HistoryProgress::follow(&history, shown, read);

    let names = |at: &ProgressAtSave| return at.kept.place.file_name();
    assert_eq!(progress.saves.iter().map(names).collect::<Vec<String>>(), ["first", "second", "third"]);
    let edited: Vec<bool> = progress.saves.iter().map(|at| return at.kept.is_edited).collect();
    assert_eq!(edited, [false, true, false]);
    let [first, second, third] = progress.saves.as_slice() else { panic!("three saves") };
    assert!(first.changed.is_empty(), "nothing is known of the time before the first save");
    assert_eq!(second.done, first.done.saturating_add(1));
    let changed: Vec<(&str, bool)> =
        second.changed.iter().map(|item| return (item.category_id.as_str(), item.is_done)).collect();
    assert_eq!(changed, [("tags", true)], "the save of the other game between them is passed over");
    assert!(third.changed.is_empty(), "a save with the same progress is a point of its own");
    assert_eq!((third.done, third.total), (second.done, first.total));
    assert!(first.game_percent.is_some());

    let reasons: Vec<(String, &str)> = progress
        .left_out
        .iter()
        .map(|left| return (left.kept.place.file_name(), left.reason.as_str()))
        .collect();
    assert_eq!(reasons, [("episode".to_string(), OTHER_GAME), ("broken".to_string(), "the save is too short")]);
}

#[test]
fn a_set_with_one_save_has_one_point()
{
    let reading = sample("gta-sa", "progress_fixture.b");
    let read = |_: &KeptSave| return Ok(Arc::new(sample("gta-sa", "progress_fixture.b")));
    let shown = ShownSave { place: None, reading: &reading };
    let progress = HistoryProgress::follow(&history_of(&[("only", 10)], ""), shown, read);
    assert_eq!((progress.saves.len(), progress.left_out.len()), (1, 0));
}

/// The same save with nothing done at all.
fn from_the_start(mut reading: SaveReading) -> SaveReading
{
    for report in &mut reading.report.categories
    {
        report.item_states.iter_mut().for_each(|state| *state = state.map(|_| return false));
        (report.done, report.missing) = (0, report.total);
    }
    return reading;
}

#[test]
fn the_story_is_that_of_the_shown_save_and_not_of_another_playthrough()
{
    let reading = sample("gta-sa", "progress_fixture.b");
    // Another player's save was put into the set, and a new game began after it.
    let saves = [("new", 10), ("theirs", 20), ("new too", 30), ("theirs later", 40), ("undone", 50)];
    let read = |kept: &KeptSave| {
        let sample = sample("gta-sa", "progress_fixture.b");
        let is_new = !kept.place.file_name().starts_with("theirs");
        return Ok(Arc::new(if is_new { from_the_start(sample) } else { sample }));
    };
    let told = |history: &SaveHistory, name: &str| {
        let shown = place(name);
        let shown = ShownSave { place: Some(&shown), reading: &reading };
        let progress = HistoryProgress::follow(history, shown, read);
        let names = progress.saves.iter().map(|at| return at.kept.place.file_name());
        assert!(progress.left_out.iter().all(|left| return left.reason == OTHER_PLAYTHROUGH));
        return names.collect::<Vec<String>>();
    };
    assert_eq!(told(&history_of(&saves, ""), "undone"), ["new", "new too", "undone"]);
    // What is done in a new game may well be done in an older one too.
    assert_eq!(told(&history_of(&saves, ""), "theirs"), ["new", "theirs", "theirs later"]);
    assert_eq!(told(&history_of(&saves, ""), "theirs later"), ["new", "theirs", "theirs later"], "whichever is shown");
    let one_file: Vec<(&str, u64)> = vec![("theirs", 10), ("undone", 50)];
    assert_eq!(told(&history_of(&one_file, "undone"), "undone"), ["undone"], "an edit of another file");
}

/// A checklist whose points the game needs, with districts that change hands.
const POINTS_AND_TURF: &str = r#"
[game_percent]
field = "percent"

[[category]]
id = "points"
name = "Points"
needed_for_game_percent = true
items = { count = 120, id_format = "point-{}" }
state = { array = "points", equals = 1 }

[[category]]
id = "turf"
name = "Turf"
items = { count = 60, id_format = "turf-{}" }
state = { array = "turf", equals = 1 }
"#;

/// A save with these points done and so many districts held.
fn evaluated(checklist: &str, points: &Range<usize>, turf: usize) -> SaveReading
{
    let progress = parse_progress(checklist).expect("the checklist parses");
    let categories = progress.categories.iter().map(|category| {
        let held = if category.id == "points" { points.clone() } else { 0..turf };
        let states: Vec<Option<bool>> = (0..category.items.len()).map(|index| return Some(held.contains(&index))).collect();
        return CategoryProgress {
            id: category.id.clone(),
            name: category.name.clone(),
            done: held.len(),
            missing: states.len().saturating_sub(held.len()),
            unknown: 0,
            total: states.len(),
            percent: 0.0,
            count: None,
            unknown_reason: None,
            not_counted: None,
            missing_items: Vec::new(),
            unknown_items: Vec::new(),
            left_out_items: Vec::new(),
            marked_by_hand: Vec::new(),
            item_states: states,
        };
    });
    let report = ProgressReport {
        package: None,
        save_doubt: None,
        count_doubt: None,
        game_percent: None,
        campaign: None,
        save_name: None,
        played_seconds: None,
        true_percent_by_item: 0.0,
        true_percent_by_category: 0.0,
        categories: categories.collect(),
        story: None,
        skills: Vec::new(),
        steps: std::collections::BTreeMap::new(),
    };
    return SaveReading { kind: ChecklistKind::new(None, &progress), progress, report };
}

/// Two players who do other things first: one starts at the first point, the
/// other at the last. `a60` is a save of the first with 60 points.
fn played(name: &str) -> SaveReading
{
    let points = name.get(1..).and_then(|points| return points.parse::<usize>().ok()).expect("a player and a number");
    let done = if name.starts_with('a') { 0..points } else { 120usize.saturating_sub(points)..120 };
    return evaluated(POINTS_AND_TURF, &done, 0);
}

/// The saves of the set that tell the story of the shown one.
fn story_of(history: &SaveHistory, shown: ShownSave<'_>) -> (Vec<String>, HistoryProgress)
{
    let read = |kept: &KeptSave| return Ok(Arc::new(played(&kept.place.file_name())));
    let progress = HistoryProgress::follow(history, shown, read);
    let names = progress.saves.iter().map(|at| return at.kept.place.file_name()).collect();
    return (names, progress);
}

#[test]
fn a_short_new_game_does_not_cut_into_a_playthrough()
{
    let history = history_of(&[("a60", 10), ("a100", 20), ("b3", 30), ("a102", 40), ("b9", 50)], "");
    let told = |name: &str| {
        let shown = place(name);
        return story_of(&history, ShownSave { place: Some(&shown), reading: &played(name) }).0;
    };
    for shown in ["a60", "a100", "a102"]
    {
        assert_eq!(told(shown), ["a60", "a100", "a102"], "{shown} is shown");
    }
    for shown in ["b3", "b9"]
    {
        assert_eq!(told(shown), ["b3", "b9"], "{shown} is shown");
    }

    let before = |name: &str| {
        let shown = place(name);
        let shown = ShownSave { place: Some(&shown), reading: &played(name) };
        let read = |save: &SavePlace| return Ok(Arc::new(played(&save.file_name())));
        let found = save_before(&history, shown, read);
        return found.map(|(save, _)| return save.place.file_name());
    };
    assert_eq!(before("a102").as_deref(), Some("a100"), "not the new game between them");
    assert_eq!(before("b9").as_deref(), Some("b3"));
    assert_eq!(before("b3"), None, "nothing leads up to the new game");
}

/// The save before `name`, by the history.
fn before(history: &SaveHistory, name: &str) -> Option<String>
{
    let shown = played(name);
    let read = |place: &SavePlace| return Ok(Arc::new(played(&place.file_name())));
    let found = save_before(history, ShownSave { place: Some(&place(name)), reading: &shown }, read);
    return found.map(|(kept, _)| return kept.place.file_name());
}

#[test]
fn a_save_that_tells_nothing_new_is_passed_over()
{
    let history = history_of(&[("a40", 10), ("a50", 20), ("a51", 30), ("a52", 40)], "");
    let read = |place: &SavePlace| return Ok(Arc::new(played(&place.file_name())));
    let shown = played("a52");
    let found = |differs: &dyn Fn(usize) -> bool| {
        let shown = ShownSave { place: Some(&place("a52")), reading: &shown };
        let done = |save: &SaveReading| return save.report.categories.iter().map(|category| return category.completed).sum::<usize>();
        let found = save_before_a_change(&history, shown, read, |save| return differs(done(save)));
        return found.map(|(kept, _)| return kept.place.file_name());
    };
    assert_eq!(found(&|_| return true).as_deref(), Some("a51"), "the save before says enough");
    assert_eq!(found(&|done| return done < 50).as_deref(), Some("a40"));
    assert_eq!(found(&|_| return false).as_deref(), Some("a51"), "with nothing to tell it stays the save before");
}

#[test]
fn an_edit_that_was_taken_back_is_no_step_on_the_way()
{
    let saves = [("a40", 10), ("a50", 20), ("a42", 30)];
    let history = history_with(&saves, "a50", &["a50"], Vec::new());
    assert_eq!(before(&history, "a42").as_deref(), Some("a40"));
    let shown = played("a42");
    let (names, progress) = story_of(&history, ShownSave { place: Some(&place("a42")), reading: &shown });
    assert_eq!(names, ["a40", "a42"]);
    let left: Vec<&str> = progress.left_out.iter().map(|left| return left.reason.as_str()).collect();
    assert_eq!(left, [TAKEN_BACK]);
    // The user can look at it all the same.
    let shown = played("a50");
    let (names, _) = story_of(&history, ShownSave { place: Some(&place("a50")), reading: &shown });
    assert!(names.contains(&"a50".to_string()));
}

#[test]
fn saves_from_after_the_one_the_player_went_back_to_are_left_behind()
{
    // After the save of second 30 the one of second 10 was put back.
    let back = WentBack { to_unix: 10, at_unix: 30 };
    let saves = [("a40", 10), ("a44", 20), ("a48", 30), ("a42", 40)];
    let history = history_with(&saves, "", &[], vec![back]);
    assert_eq!(before(&history, "a42").as_deref(), Some("a40"));
    assert_eq!(before(&history, "a48").as_deref(), Some("a44"), "that way had its own steps");
    for (name, expected) in [("a42", ["a40", "a42"].as_slice()), ("a40", &["a40", "a42"]), ("a48", &["a40", "a44", "a48"])]
    {
        let shown = played(name);
        let (names, _) = story_of(&history, ShownSave { place: Some(&place(name)), reading: &shown });
        assert_eq!(names, expected, "from {name}");
    }
    // Going back was undone: the saves from before it were put back at 35.
    let undone = history_with(&saves, "", &[], vec![back, WentBack { to_unix: 30, at_unix: 35 }]);
    let shown = played("a48");
    let (names, _) = story_of(&undone, ShownSave { place: Some(&place("a48")), reading: &shown });
    assert_eq!(names, ["a40", "a44", "a48", "a42"]);
}

#[test]
fn another_game_saved_over_an_edited_save_is_another_playthrough()
{
    let kept = |content: &str, is_edited: bool| {
        return KeptSave {
            place: SavePlace::File(PathBuf::from("X:/saves/slot")),
            written_unix: 10,
            content: PathBuf::from(content),
            identity: content.to_string(),
            is_edited,
            is_taken_back: false,
        };
    };
    let history = history_of(&[], "");
    let (mine, edited, other) = (played("a60"), played("b61"), played("b2"));
    let (first, second, third) = (kept("first", false), kept("second", true), kept("third", false));
    let first = Step::new(&mine, Some(&first), &history);
    let second = Step::new(&edited, Some(&second), &history);
    let third = Step::new(&other, Some(&third), &history);
    assert!(first.can_lead_to(&second), "an edit may take anything back");
    assert!(!second.can_lead_to(&third), "a new game in its slot does not go on from it");
}

#[test]
fn a_save_from_elsewhere_has_the_story_that_leads_up_to_it()
{
    let history = history_of(&[("a60", 10), ("a100", 20), ("b3", 30)], "");
    let main = HistorySource::Set("main".to_string());
    let (names, progress) = story_of(&history, ShownSave { place: None, reading: &played("a110") });
    assert_eq!(names, ["a60", "a100"], "the newest save of the set is another player's");
    assert_eq!(progress.why_empty(&main), None);

    let only_theirs = history_of(&[("a60", 10), ("a100", 20)], "");
    let (names, progress) = story_of(&only_theirs, ShownSave { place: None, reading: &played("b9") });
    assert!(names.is_empty(), "{names:?}");
    assert!(progress.why_empty(&main).is_some_and(|reason| return reason.contains("is not from the save set `main`")));
    let nothing = HistoryProgress::default();
    assert!(nothing.why_empty(&main).is_some_and(|reason| return reason.contains("holds no save of this game")));
}

#[test]
fn districts_that_are_lost_do_not_start_another_playthrough()
{
    let leads = |checklist: &str| {
        let (then, now) = (evaluated(checklist, &(0..10), 60), evaluated(checklist, &(0..12), 0));
        return can_lead_to(then.evaluated(), now.evaluated());
    };
    assert!(leads(POINTS_AND_TURF), "the game does not need them");
    assert!(!leads(&POINTS_AND_TURF.replace("needed_for_game_percent = true\n", "")), "nothing says what it needs");
}
