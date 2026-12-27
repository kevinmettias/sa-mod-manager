//! What the game's own 100% needs: figures, items that can still fill it, and
//! the declarations that are refused.

use super::*;

const DECLARED: &str = r#"
[game_percent]
field = "progress.percent_complete"

[[category]]
id = "tags"
name = "Tags"
needed_for_game_percent = 2
items = { count = 4, id_format = "tag-{}" }
state = { array = "tags", equals = 255 }

[[category]]
id = "jumps"
name = "Jumps"
needed_for_game_percent = true
item = [
    { id = "north", name = "North", state = { field = "jumps[0].completed" } },
    { id = "added", name = "Added by a mod", needed_for_game_percent = false, state = { field = "jumps[1].completed" } },
]

[[category]]
id = "snapshots"
name = "Snapshots"
items = { count = 5, id_format = "snapshot-{}" }
state = { count_field = "counters.snapshots" }
"#;

/// The checklist of a save with these tags at 255 of four, and both jumps done.
fn report_of(tags: [bool; 4], text: &str) -> (ProgressLayout, ProgressReport)
{
    let mut bytes = vec![0u8; 32];
    let sprayed = tags.map(|tag| return if tag { 255 } else { 0 });
    for (at, value) in [(0, 4), (8, 5), (16, 1), (18, 1)].into_iter().chain((12..).zip(sprayed))
    {
        *bytes.get_mut(at).expect("a byte of the save") = value;
    }
    let layout = parse_save_layout(SAVE_LAYOUT).expect("the layout parses");
    let annotated = layout.match_file("demo.sav", 32).expect("the format fits").interpret(&bytes).expect("the save reads");
    let progress = parse_progress(text).expect("the checklist parses");
    let report = evaluate_progress(&progress, &annotated, &ManualMarks::default());
    return (progress, report);
}

fn part_of(progress: &ProgressLayout, report: &ProgressReport, id: &str) -> Option<NeededPart>
{
    let mut both = progress.categories.iter().zip(&report.categories);
    let (category, report) = both.find(|(category, _)| return category.id == id).expect("the category");
    return category.needed_part(report);
}

#[test]
fn enough_items_complete_the_part_and_extra_content_adds_nothing()
{
    let (progress, report) = report_of([true, false, false, false], DECLARED);
    assert!(progress.tells_needed());
    let tags = part_of(&progress, &report, "tags").expect("tags are needed");
    assert_eq!(tags, NeededPart { done: 1, total: 2, any_of: Some(4) });
    let jumps = part_of(&progress, &report, "jumps").expect("jumps are needed");
    assert_eq!(jumps, NeededPart { done: 1, total: 1, any_of: None }, "the one a mod adds is extra");
    assert_eq!(part_of(&progress, &report, "snapshots"), None);
    let all = progress.needed_in_all(&report).expect("the package says it");
    assert_eq!((all.done, all.total, all.is_complete()), (2, 3, false));

    let (progress, report) = report_of([true, true, true, false], DECLARED);
    let all = progress.needed_in_all(&report).expect("the package says it");
    assert_eq!((all.done, all.total, all.is_complete()), (3, 3, true), "the third tag is one more than needed");
}

#[test]
fn an_item_is_needed_while_it_can_still_fill_the_part()
{
    let needed = |tags: [bool; 4]| {
        let (progress, report) = report_of(tags, DECLARED);
        let category = progress.categories.first().expect("tags");
        let report = report.categories.first().expect("tags");
        return category.needed_items(report);
    };
    assert_eq!(needed([true, false, false, false]), [true, true, true, true], "any of the four");
    assert_eq!(needed([true, false, true, false]), [true, false, true, false], "two are enough");
}

/// The report of a category with only what the game needs of it.
fn needed_report_of(tags: [bool; 4], id: &str) -> CategoryProgress
{
    let (progress, report) = report_of(tags, DECLARED);
    let mut both = progress.categories.iter().zip(&report.categories);
    let (category, report) = both.find(|(category, _)| return category.id == id).expect("the category");
    return category.needed_report(report);
}

#[test]
fn what_the_game_no_longer_needs_is_not_missing()
{
    let enough = needed_report_of([true, false, true, false], "tags");
    assert_eq!((enough.done, enough.missing, enough.total, enough.missing_items.len()), (2, 0, 2, 0));
    let open = needed_report_of([true, false, false, false], "tags");
    assert_eq!((open.done, open.missing, open.total, open.missing_items.len()), (1, 3, 4, 3), "any of the three can fill it");
    let jumps = needed_report_of([true, false, false, false], "jumps");
    assert_eq!((jumps.done, jumps.total), (1, 1), "the one a mod adds is extra");
}

#[test]
fn every_item_stays_needed_where_a_total_in_the_save_contradicts_them()
{
    let all_needed = DECLARED.replace("needed_for_game_percent = 2", "needed_for_game_percent = true");
    let (progress, report) = report_of([true; 4], &all_needed);
    let tags = progress.categories.iter().find(|category| return category.id == "tags").expect("tags");
    let mut contradicted = report.categories.iter().find(|report| return report.id == "tags").expect("tags").clone();
    contradicted.item_states = vec![None; 4];
    assert!(tags.needed_part(&contradicted).is_some_and(|part| return part.is_complete()), "the total says four");
    assert_eq!(tags.needed_items(&contradicted), [true; 4], "and the items are listed all the same");
}

#[test]
fn a_package_that_says_nothing_has_no_such_part()
{
    let silent = DECLARED
        .replace("needed_for_game_percent = false, ", "")
        .lines()
        .filter(|line| return !line.starts_with("needed_for_game_percent"))
        .collect::<Vec<&str>>()
        .join("\n");
    let (progress, report) = report_of([true; 4], &silent);
    assert!(!progress.tells_needed());
    assert_eq!(progress.needed_in_all(&report), None);
}

#[test]
fn what_cannot_be_needed_is_refused()
{
    let refused = |old: &str, new: &str| {
        let text = DECLARED.replace(old, new);
        assert_ne!(text, DECLARED);
        return parse_progress(&text).expect_err("the declaration is refused").to_string();
    };
    assert!(refused("needed_for_game_percent = 2", "needed_for_game_percent = 5").contains("5 of 4 items"));
    assert!(refused("needed_for_game_percent = 2", "needed_for_game_percent = \"some\"").contains("invalid progress.toml"));
    assert!(refused("[game_percent]\nfield = \"progress.percent_complete\"", "").contains("not declared"));
    let points = "counts_toward_game_percent = true\nneeded_for_game_percent = true\nitem";
    assert!(refused("needed_for_game_percent = true\nitem", points).contains("needs all of its items"));
}

#[test]
fn a_file_can_hold_only_what_the_game_needs()
{
    let (progress, report) = report_of([true, true, false, false], DECLARED);
    let listed = |only_needed: bool| {
        let mut checklist = ExportedChecklist::headed(&progress, &report, "demo.sav");
        checklist.list_categories(&progress, &report, &[], only_needed);
        let groups = checklist.groups.iter().map(|group| return (group.name.clone(), group.done, group.total, group.items.len()));
        return groups.collect::<Vec<_>>();
    };
    let group = |name: &str, done: usize, total: usize, items: usize| return (name.to_string(), done, total, items);
    assert_eq!(listed(false), [group("Tags", 2, 4, 4), group("Jumps", 2, 2, 2), group("Snapshots", 5, 5, 5)]);
    assert_eq!(listed(true), [group("Tags", 2, 2, 2), group("Jumps", 1, 1, 1)], "two tags are enough, and both are done");
    let notes = ExportedChecklist::headed(&progress, &report, "demo.sav").notes;
    assert!(notes.contains(&"What the game counts: 3 of 3 (100.00%)".to_string()), "{notes:?}");
}
