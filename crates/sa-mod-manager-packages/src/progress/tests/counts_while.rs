//! Items a save holds before they count, such as the districts a gang has in a
//! new game.

use super::*;
use crate::progress::{ItemMark, marks_of_category, plan_marks, unmarkable_items};

const DECLARED: &str = r#"
[[category]]
id = "tags"
name = "Tags"
counts_while = { field = "jumps[0].completed", equals = true, note = "the wars are closed" }
mark = { with = [{ field = "counters.snapshots", add = 1 }] }
items = { count = 4, id_format = "tag-{}" }
state = { array = "tags", equals = 255 }

[[category]]
id = "snapshots"
name = "Snapshots"
counts_while = { field = "jumps[0].completed", equals = true, note = "the wars are closed" }
items = { count = 9, id_format = "snapshot-{}" }
state = { count_field = "counters.snapshots" }
"#;

/// A save with two tags of four and five snapshots, its wars open or not.
fn save(is_open: bool, tags: [u8; 4]) -> crate::AnnotatedLayout
{
    let mut bytes = vec![0u8; 32];
    for (at, value) in [(0, 4), (8, 5), (16, u8::from(is_open))].into_iter().chain((12..).zip(tags))
    {
        *bytes.get_mut(at).expect("a byte of the save") = value;
    }
    let editable = SAVE_LAYOUT.replace(r#"element = { type = "u8" }"#, r#"element = { type = "u8", edit = { max = 255 } }"#);
    let layout = parse_save_layout(&editable).expect("the layout parses");
    return layout.match_file("demo.sav", 32).expect("the format fits").interpret(&bytes).expect("the save reads");
}

const TWO: [u8; 4] = [255, 255, 0, 0];

#[test]
fn what_a_save_holds_counts_only_once_the_field_says_so()
{
    let progress = parse_progress(DECLARED).expect("the checklist parses");
    let of = |is_open: bool| {
        let report = evaluate_progress(&progress, &save(is_open, TWO), &ManualMarks::default());
        return report.categories.into_iter().map(|category| return (category.done, category.missing, category.not_counted)).collect::<Vec<_>>();
    };
    assert_eq!(of(true), [(2, 2, None), (5, 4, None)]);
    let note = |held: usize| return Some(format!("the save holds {held} that do not count yet: the wars are closed"));
    assert_eq!(of(false), [(0, 4, note(2)), (0, 9, note(5))]);
}

#[test]
fn nothing_can_be_marked_before_it_counts()
{
    let progress = parse_progress(DECLARED).expect("the checklist parses");
    let closed = save(false, TWO);
    let mark = ItemMark { category: "tags".to_string(), item: "tag-3".to_string(), done: true };
    let refused = plan_marks(&progress, &closed, std::slice::from_ref(&mark)).expect_err("the wars are closed").to_string();
    assert!(refused.contains("cannot be marked: the wars are closed"), "{refused}");
    let all = marks_of_category(&progress, &closed, "tags", true).expect("a known category");
    assert_eq!((all.marks.len(), all.left.len()), (0, 4));
    assert!(unmarkable_items(&progress, &closed).values().all(|reason| return reason == "the wars are closed"));
    assert!(plan_marks(&progress, &save(true, TWO), &[mark]).is_ok());
}

#[test]
fn an_edit_moves_what_belongs_to_an_item_and_not_what_starts_to_count()
{
    let progress = parse_progress(DECLARED).expect("the checklist parses");
    let written = |before: &crate::AnnotatedLayout, after: &crate::AnnotatedLayout| {
        let writes = progress.linked_writes(before, after).expect("the linked fields");
        return writes.into_iter().map(|write| return format!("{}={}", write.path, write.value)).collect::<Vec<String>>();
    };
    let three = [255, 255, 255, 0];
    assert_eq!(written(&save(false, TWO), &save(false, three)), ["counters.snapshots=6"], "held, though it does not count");
    assert!(written(&save(false, TWO), &save(true, TWO)).is_empty(), "nothing is won by opening the wars");
}

#[test]
fn a_rule_that_cannot_work_is_refused_when_the_data_loads()
{
    let refused = |from: &str, to: &str| {
        let text = DECLARED.replacen(from, to, 1);
        assert_ne!(text, DECLARED);
        return parse_progress(&text).expect_err("the data is wrong").to_string();
    };
    assert!(refused("note = \"the wars are closed\"", "note = \" \"").contains("`note`"));
    assert!(refused("field = \"jumps[0].completed\"", "field = \"\"").contains("`field`"));
    assert!(refused("name = \"Tags\"\n", "name = \"Tags\"\ncounts_toward_game_percent = true\n").contains("counts_while"));
}

#[test]
fn a_save_without_the_field_counts_nothing()
{
    let elsewhere = DECLARED.replace("jumps[0].completed", "gang_wars.enabled");
    let progress = parse_progress(&elsewhere).expect("the checklist parses");
    let report = evaluate_progress(&progress, &save(true, TWO), &ManualMarks::default());
    let tags = report.categories.first().expect("the tags");
    assert_eq!(tags.done, 0);
    assert!(tags.not_counted.as_deref().is_some_and(|note| return note.contains("does not hold `gang_wars.enabled`")));
}
