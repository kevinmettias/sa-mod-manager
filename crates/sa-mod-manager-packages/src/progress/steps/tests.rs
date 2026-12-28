//! Items in steps, read from a save made up of single bytes.

use super::*;
use crate::progress::story::parse_story;
use crate::progress::{ManualMarks, ProgressReport, evaluate_progress, parse_progress};
use crate::save_layout::parse_save_layout;

/// Two records of a next meeting, whether it is open and when it is due, then
/// the clock.
const SAVE: &str = r#"
[[format]]
id = "demo"
match = { size = 16 }
endian = "little"

[[format.array]]
path = "met"
at = 0
count = 2
stride = 6
element = { fields = [
    { path = "next", at = 0, type = "u8" },
    { path = "due", at = 1, type = "u8" },
    { path = "day", at = 2, type = "i8" },
    { path = "month", at = 3, type = "i8" },
    { path = "hour", at = 4, type = "i8" },
    { path = "minute", at = 5, type = "i8" },
] }

[[format.field]]
path = "clock.day"
at = 12
type = "u8"

[[format.field]]
path = "clock.month"
at = 13
type = "u8"

[[format.field]]
path = "clock.hour"
at = 14
type = "u8"

[[format.field]]
path = "clock.minute"
at = 15
type = "u8"
"#;

const CHECKLIST: &str = r#"
[[category]]
id = "people"
name = "People"

[category.steps]
called = "meetings"
field = "next"
finished = 99
open = "due"
until = { day = "day", month = "month", hour = "hour", minute = "minute" }
now = { day = "clock.day", month = "clock.month", hour = "clock.hour", minute = "clock.minute" }

[[category.item]]
id = "ann"
name = "Ann"
state = { field = "met[0].next", equals = 99 }
steps = { record = "met[0]", count = 3 }

[[category.item]]
id = "ben"
name = "Ben"
state = { field = "met[1].next", equals = 99 }
steps = { record = "met[1]", count = 1 }
"#;

/// Day 8 of month 1, 6:05.
const CLOCK: [u8; 4] = [8, 1, 6, 5];
/// What a date holds that was never set.
const NONE: u8 = 0xFF;

fn save(ann: [u8; 6], ben: [u8; 6], clock: [u8; 4]) -> AnnotatedLayout
{
    let bytes: Vec<u8> = ann.into_iter().chain(ben).chain(clock).collect();
    let layout = parse_save_layout(SAVE).expect("the save layout parses");
    return layout.match_file("slot", 16).expect("the format fits").interpret(&bytes).expect("the save reads");
}

const BEN: [u8; 6] = [1, 1, NONE, NONE, NONE, NONE];

fn ann(met: [u8; 6], clock: [u8; 4]) -> ItemSteps
{
    let progress = parse_progress(CHECKLIST).expect("the checklist parses");
    return progress.item_steps(&save(met, BEN, clock)).remove("people/ann").expect("Ann is done in steps");
}

fn words(met: [u8; 6], clock: [u8; 4]) -> String
{
    return ann(met, clock).in_words().expect("three meetings are told");
}

#[test]
fn a_waiting_step_says_from_when_it_can_take_place()
{
    assert_eq!(words([3, 0, 11, 1, 14, 3], CLOCK), "2 of 3 meetings, the third from day 11, 14:03, in 3 days of the game");
    assert_eq!(words([3, 0, 8, 1, 14, 3], CLOCK), "2 of 3 meetings, the third from day 8, 14:03, in 8 hours of the game");
    assert_eq!(words([2, 0, 8, 1, 7, 0], CLOCK), "1 of 3 meetings, the second from day 8, 7:00, in 55 minutes of the game");
    assert_eq!(words([2, 0, 2, 2, 7, 0], CLOCK), "1 of 3 meetings, the second from day 2 of the next month, 7:00");
    assert_eq!(words([2, 0, 2, 1, 7, 0], [30, 12, 6, 5]), "1 of 3 meetings, the second from day 2 of the next month, 7:00");
    assert_eq!(words([2, 0, NONE, NONE, NONE, NONE], CLOCK), "1 of 3 meetings, the second comes later");
}

#[test]
fn a_step_that_is_open_or_whose_day_has_come_can_take_place()
{
    let now = "2 of 3 meetings, the third can take place now";
    assert_eq!(words([3, 1, 11, 1, 14, 3], CLOCK), now);
    assert_eq!(words([3, 0, 8, 1, 6, 5], CLOCK), now, "the game has not looked at its clock yet");
    assert_eq!(words([3, 0, 20, 12, 6, 5], [2, 1, 6, 5]), now, "it was due in the month before");
    assert_eq!(words([3, 0, 20, 3, 6, 5], [2, 5, 6, 5]), now, "it was due two months ago");
}

#[test]
fn the_number_counts_what_is_behind_the_player()
{
    let not_begun = ann([0, 0, NONE, NONE, NONE, NONE], CLOCK);
    assert_eq!((not_begun.done, not_begun.number(), not_begun.next.as_ref()), (0, 1, Some(&NextStep::NotOpen)));
    assert_eq!(not_begun.in_words().as_deref(), Some("0 of 3 meetings"));
    let all = ann([99, 0, NONE, NONE, NONE, NONE], CLOCK);
    assert_eq!((all.done, all.number(), all.next.as_ref()), (3, 3, None));
    assert_eq!(all.in_words().as_deref(), Some("3 of 3 meetings"));
    let past_the_last = ann([4, 1, NONE, NONE, NONE, NONE], CLOCK);
    assert_eq!((past_the_last.done, past_the_last.number()), (3, 3), "the last is behind, though the game has not closed it");
}

#[test]
fn a_single_step_is_no_count_worth_telling()
{
    let progress = parse_progress(CHECKLIST).expect("the checklist parses");
    let steps = progress.item_steps(&save([3, 1, 0, 0, 0, 0], BEN, CLOCK));
    let ben = steps.get("people/ben").expect("Ben has a step");
    assert_eq!((ben.next.as_ref(), ben.in_words()), (Some(&NextStep::Now), None));
}

fn report(story: &str, met: [u8; 6]) -> ProgressReport
{
    let mut progress = parse_progress(CHECKLIST).expect("the checklist parses");
    progress.story = Some(parse_story(story, &progress).expect("the story parses"));
    return evaluate_progress(&progress, &save(met, BEN, CLOCK), &ManualMarks::default());
}

const STORY: &str = r#"
[[story_part]]
id = "town"
name = "The town"
items = ["people/ben"]

[[available]]
items = ["people/ann"]
place = "At the pier"
"#;

#[test]
fn what_waits_cannot_be_done_now_though_the_story_has_opened_it()
{
    let waiting = report(STORY, [3, 0, 11, 1, 14, 3]);
    let story = waiting.story.as_ref().expect("the story is told");
    let ann = story.of("people", "ann").expect("Ann has a line");
    assert!(ann.availability.is_shut(), "{:?}", ann.availability);
    assert_eq!(ann.hint().as_deref(), Some("from day 11, 14:03"));
    let whole = "So far: 2 of 3 meetings, the third from day 11, 14:03, in 3 days of the game. Where: At the pier.";
    assert_eq!(ann.in_words(), whole, "the day is told once");
    assert_eq!(ann.hint_and_advice().as_deref(), Some(whole));
    assert!(ann.when_rows().is_empty());
    assert_eq!(ann.when_in_words(), "Can be done from day 11, 14:03.");
    let rows = ann.facts.rows();
    let told: Vec<&str> = rows.iter().map(|(kind, _)| return kind.label()).collect();
    assert_eq!(told, ["So far", "Where"]);

    let open = report(STORY, [3, 1, 11, 1, 14, 3]);
    let story = open.story.as_ref().expect("the story is told");
    assert!(!story.of("people", "ann").expect("Ann has a line").availability.is_shut());

    let json = serde_json::to_value(&waiting).expect("the report can be written");
    assert_eq!(json.pointer("/steps/people~1ann/done"), Some(&serde_json::json!(2)));
    assert_eq!(json.pointer("/steps/people~1ann/next/state"), Some(&serde_json::json!("waits")));
}

#[test]
fn seconds_are_told_as_a_time()
{
    let played = |done: usize, count: usize| return ItemSteps { called: "seconds".to_string(), done, count, next: None };
    let told = |done: usize| return played(done, 180_000).in_words();
    assert_eq!(told(57_957).as_deref(), Some("16 h 5 min of 50 h"));
    assert_eq!(told(3_605).as_deref(), Some("1 h of 50 h"), "five seconds say nothing beside an hour");
    assert_eq!(told(0).as_deref(), Some("0 min of 50 h"));
    assert_eq!(played(250, 300).in_brief().as_deref(), Some("4 min 10 s of 5 min"));
    assert_eq!(played(300, 600).in_words_from(Some(50)), "50 s → 5 min");
}

#[test]
fn what_waits_still_says_what_ends_it()
{
    let waiting = report(&format!("{STORY}until = [\"people/ben\"]\n"), [3, 0, 11, 1, 14, 3]);
    let ann = waiting.story.as_ref().and_then(|story| return story.of("people", "ann")).expect("Ann has a line");
    assert_eq!(ann.when_in_words(), "Can be done from day 11, 14:03, and ends with “Ben”.");
    assert!(ann.in_words().starts_with("Can be done from day 11, 14:03, and ends with “Ben”. So far: "), "{}", ann.in_words());
}

#[test]
fn steps_that_say_too_little_are_refused_when_the_data_loads()
{
    for (from, to, expected) in [
        ("called = \"meetings\"\n", "", "needs `called`"),
        ("field = \"next\"\n", "", "needs the `field`"),
        ("open = \"due\"\n", "", "`until` without `open`"),
        (", count = 3 }", " }", "needs a `count`"),
        (", count = 3 }", ", count = 0 }", "needs a `count`"),
    ]
    {
        let error = parse_progress(&CHECKLIST.replace(from, to)).expect_err("refused").to_string();
        assert!(error.contains(expected) && error.contains("people"), "{expected}: {error}");
    }
    let unused = CHECKLIST.lines().filter(|line| return !line.starts_with("steps = ")).collect::<Vec<_>>().join("\n");
    assert!(parse_progress(&unused).is_err(), "nothing has the steps that the category describes");
}
