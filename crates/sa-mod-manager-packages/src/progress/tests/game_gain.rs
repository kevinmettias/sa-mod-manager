//! What the categories add to the game's own percentage, and when.

use super::*;
use crate::progress::GameGain;

const DECLARED: &str = r#"
[game_percent]
field = "progress.percent_complete"

[[category]]
id = "tags"
name = "Tags"
needed_for_game_percent = true
adds_to_game_percent = { points = 60 }
items = { count = 4, id_format = "tag-{}" }
state = { array = "tags", equals = 255 }

[[category]]
id = "jumps"
name = "Jumps"
needed_for_game_percent = true
adds_to_game_percent = { points = 40, together = true }
item = [
    { id = "ann-north", name = "North", state = { field = "jumps[0].completed" } },
    { id = "ben-south", name = "South", state = { field = "jumps[1].completed" } },
]

[[category]]
id = "snapshots"
name = "Snapshots"
items = { count = 5, id_format = "snapshot-{}" }
state = { count_field = "counters.snapshots" }
"#;

/// The checklist of a save with this percentage, these tags and these jumps.
fn report_of(percent: u8, tags: [bool; 4], jumps: [bool; 2], text: &str) -> (ProgressLayout, ProgressReport)
{
    let mut bytes = vec![0u8; 32];
    let sprayed = tags.map(|tag| return if tag { 255 } else { 0 });
    let completed = jumps.map(u8::from);
    let header = [(0, 4), (4, percent), (8, 5), (16, completed[0]), (18, completed[1])];
    for (at, value) in header.into_iter().chain((12..).zip(sprayed))
    {
        *bytes.get_mut(at).expect("a byte of the save") = value;
    }
    let layout = parse_save_layout(SAVE_LAYOUT).expect("the layout parses");
    let annotated = layout.match_file("demo.sav", 32).expect("the format fits").interpret(&bytes).expect("the save reads");
    let progress = parse_progress(text).expect("the checklist parses");
    let report = evaluate_progress(&progress, &annotated, &ManualMarks::default());
    return (progress, report);
}

fn words(gain: Option<&GameGain>) -> Option<String>
{
    return gain.and_then(GameGain::next_in_words);
}

#[test]
fn a_category_adds_its_points_with_each_item_or_at_its_end()
{
    let (progress, report) = report_of(15, [true, false, false, false], [true, false], DECLARED);
    let gains = progress.game_gains(&report);
    let [Some(tags), Some(jumps), None] = gains.as_slice() else
    {
        panic!("two categories add to the figure: {gains:?}");
    };
    assert_eq!((tags.reached, tags.left()), (15.0, 45.0));
    assert_eq!(words(Some(tags)).as_deref(), Some("each adds 15%"));
    assert_eq!((jumps.reached, jumps.left()), (0.0, 40.0), "the first of two adds nothing yet");
    assert_eq!(words(Some(jumps)).as_deref(), Some("1 more adds 40%"));
    assert_eq!(progress.best_gains_in_words(&report).as_deref(), Some("Jumps, 1 more adds 40%; Tags, each adds 15%"));

    let (progress, report) = report_of(100, [true; 4], [true; 2], DECLARED);
    assert!(progress.game_gains(&report).iter().all(|gain| return words(gain.as_ref()).is_none()), "nothing is left");
    assert_eq!(progress.best_gains_in_words(&report), None);
}

#[test]
fn parts_of_a_category_are_added_one_by_one()
{
    let in_parts = DECLARED.replace("together = true", "together = [\"ann-\", \"ben-\"]");
    let (progress, report) = report_of(20, [false; 4], [false, true], &in_parts);
    let jumps = progress.game_gains(&report).into_iter().nth(1).flatten().expect("the jumps add to it");
    assert_eq!((jumps.reached, words(Some(&jumps)).as_deref()), (20.0, Some("1 more adds 20%")));
}

#[test]
fn a_figure_the_checklist_does_not_add_up_to_is_told()
{
    let other = |percent: u8| {
        let (progress, report) = report_of(percent, [true, true, false, false], [false; 2], DECLARED);
        return progress.other_game_percent(&report);
    };
    assert_eq!(other(30), None);
    assert_eq!(other(29), None, "the game can have dropped the decimals");
    assert_eq!(other(80), Some(30.0));
}

#[test]
fn points_of_the_game_are_worth_the_same_each()
{
    let points = DECLARED
        .replace("needed_for_game_percent = true\nadds_to_game_percent = { points = 60 }", "counts_toward_game_percent = true")
        .replace("adds_to_game_percent = { points = 40, together = true }\n", "");
    let (progress, report) = report_of(1, [true, false, false, false], [false; 2], &points);
    let gains = progress.game_gains(&report);
    assert_eq!(words(gains.first().and_then(Option::as_ref)).as_deref(), Some("each adds 25%"));
    assert_eq!(progress.best_gains_in_words(&report), None, "no step is better than another");
}

#[test]
fn points_that_cannot_be_are_refused_when_the_data_loads()
{
    let refused = |from: &str, to: &str| {
        let text = DECLARED.replace(from, to);
        assert_ne!(text, DECLARED);
        return parse_progress(&text).expect_err("the data is wrong").to_string();
    };
    assert!(refused("points = 60", "points = 61").contains("add 101"));
    assert!(refused("points = 60", "points = 0").contains("cannot be"));
    assert!(refused("together = true", "together = [\"ann-\"]").contains("`ben-south`"));
    assert!(refused("together = true", "together = [\"ann-\", \"ben-\", \"cid-\"]").contains("has none"));
    assert!(refused("needed_for_game_percent = true\nadds", "adds").contains("needed_for_game_percent"));
}
