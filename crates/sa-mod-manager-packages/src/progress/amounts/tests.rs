//! What a game counts up to, read from a save made up of three numbers.

use crate::progress::story::parse_story;
use crate::progress::{ItemSteps, ManualMarks, evaluate_progress, parse_progress};
use crate::save_layout::parse_save_layout;

const SAVE: &str = r#"
[[format]]
id = "demo"
match = { size = 12 }
endian = "little"

[[format.field]]
path = "wars"
at = 0
type = "i32"

[[format.field]]
path = "loot"
at = 4
type = "f32"

[[format.array]]
path = "scores"
at = 8
count = 2
stride = 2
element = { fields = [ { path = "id", at = 0, type = "u8" }, { path = "best", at = 1, type = "u8" } ] }
"#;

const CHECKLIST: &str = r#"
[[category]]
id = "wars"
name = "Wars"
amount = { called = "wars won" }

[[category.item]]
id = "ten"
name = "Ten wars"
state = { field = "wars", at_least = 10 }

[[category.item]]
id = "twenty"
name = "Twenty wars"
state = { field = "wars", at_least = 20 }

[[category]]
id = "jobs"
name = "Jobs"

[[category.item]]
id = "burglar"
name = "Burglar"
state = { field = "wars", equals = 99 }
amount = { called = "dollars of loot", field = "loot", of = 10000 }

[[category.item]]
id = "friend"
name = "Friend"
state = { field = "wars", equals = 99 }
amount = { called = "%", field = "wars", of = 100, when = { field = "loot", at_least = 2000 } }

[[category.item]]
id = "driver"
name = "Driver"
state = { array = "scores", where = { field = "id", equals = 7 }, field = "best", at_least = 100 }
amount = { called = "%" }

[[category.item]]
id = "ending"
name = "Ending"
state = { array = "scores", where = { field = "id", any = [6, 7] }, field = "best", at_least = 100 }
amount = { called = "%" }
"#;

const EVERY: &str = "[[available]]\nitems = [\"wars/*\", \"jobs/*\"]\nplace = \"Town\"";

fn told_of(category: &str, item: &str, wars: i32, loot: f32) -> String
{
    return told_in(EVERY, [category, item], wars, loot);
}

fn told_in(story: &str, [category, item]: [&str; 2], wars: i32, loot: f32) -> String
{
    let layout = parse_save_layout(SAVE).expect("the layout is valid");
    let mut progress = parse_progress(CHECKLIST).expect("the checklist is valid");
    progress.story = Some(parse_story(story, &progress).expect("the story is valid"));
    let save = [wars.to_le_bytes(), loot.to_le_bytes(), [6, 20, 7, 80]].concat();
    let annotated = layout.match_file("slot", 12).expect("the format fits").interpret(&save).expect("the save reads");
    let report = evaluate_progress(&progress, &annotated, &ManualMarks::default());
    let story = report.story.expect("there is a story");
    return story.of(category, item).and_then(|standing| return standing.facts.in_words()).unwrap_or_default();
}

fn told(wars: i32, loot: f32) -> Vec<String>
{
    let items = [("wars", "ten"), ("wars", "twenty"), ("jobs", "driver"), ("jobs", "ending"), ("jobs", "burglar")];
    return items.map(|(category, item)| return told_of(category, item, wars, loot)).to_vec();
}

#[test]
fn an_item_tells_how_much_of_its_amount_the_save_has()
{
    assert_eq!(told(7, 1240.9), [
        "So far: 7 of 10 wars won. Where: Town.",
        "So far: 7 of 20 wars won. Where: Town.",
        "So far: 80%. Where: Town.",
        "So far: 80%. Where: Town.",
        "So far: 1,240 of 10,000 dollars of loot. Where: Town.",
    ]);
    assert_eq!(told(-1, 20_000.0).last().map(String::as_str), Some("Where: Town."), "more than it takes is no amount");
}

#[test]
fn an_amount_can_wait_for_a_condition()
{
    let friend = |loot: f32| return told_of("jobs", "friend", 7, loot);
    assert_eq!(friend(1999.0), "Where: Town.", "nobody was met yet");
    assert_eq!(friend(2000.0), "So far: 7%. Where: Town.");
}

#[test]
fn what_has_not_opened_yet_does_not_say_that_nothing_is_done()
{
    let story = "[[available]]\nitems = [\"wars/twenty\"]\nafter = [\"wars/ten\"]\nplace = \"Town\"";
    let twenty = |wars: i32| return told_in(story, ["wars", "twenty"], wars, 0.0);
    assert_eq!(twenty(0), "Where: Town.");
    assert_eq!(twenty(3), "So far: 3 of 20 wars won. Where: Town.");
    assert_eq!(told_of("wars", "twenty", 0, 0.0), "So far: 0 of 20 wars won. Where: Town.", "it is open, and followed");
}

#[test]
fn a_line_with_little_room_has_the_figure_alone()
{
    let brief = |called: &str, done: usize| return ItemSteps { called: called.to_string(), done, count: 10_000, next: None }.in_brief();
    assert_eq!(brief("%", 12).as_deref(), Some("12%"));
    assert_eq!(brief("dollars of loot", 1240).as_deref(), Some("1,240 of 10,000"));
    assert_eq!(brief("%", 0), None, "nothing to tell yet");
}

#[test]
fn a_percentage_is_told_with_its_goal_only_when_that_is_not_the_whole()
{
    let words = |done: usize, count: usize| return ItemSteps { called: "%".to_string(), done, count, next: None }.in_words();
    assert_eq!(words(88, 100).as_deref(), Some("88%"));
    assert_eq!(words(60, 75).as_deref(), Some("60 of 75%"));
    assert_eq!(words(0, 100), None, "it was never tried");
}

#[test]
fn an_amount_says_what_is_counted_and_how_much_it_takes()
{
    let refused = |item: &str| return parse_progress(&format!("[[category]]\nid = \"a\"\nname = \"A\"\n{item}")).expect_err("refused").to_string();
    let item = |rest: &str| return refused(&format!("[[category.item]]\nid = \"b\"\nname = \"B\"\n{rest}"));
    let cases = [
        (item("state = { field = \"x\" }\namount = { called = \"wars\" }"), "`of`"),
        (item("state = { field = \"x\", at_least = 1 }\namount = { called = \"wars\" }"), "`of`"),
        (item("state = { field = \"x\", at_least = 5 }\namount = { called = \" \" }"), "`called`"),
        (item("state = { array = \"x\", contains = 5 }\namount = { called = \"wars\", of = 5 }"), "`field`"),
        (
            item("state = { field = \"x\", at_least = 5 }\namount = { called = \"wars\" }\nsteps = { called = \"wars\", count = 5, field = \"x\" }"),
            "both `steps`",
        ),
        (refused("amount = { called = \"wars\" }\nitems = { count = 3, id_format = \"c{n}\" }\nstate = { array = \"x\" }"), "one by one"),
    ];
    for (reason, word) in cases
    {
        assert!(reason.contains(word), "{word}: {reason}");
    }
}
