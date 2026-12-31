use super::*;
use crate::parse_save_layout;

mod achievements;
mod by_hand;
mod companion_files;
mod counts_while;
mod game_gain;
mod item_names;
mod marking;
mod needed;
mod prices;
mod searched_elements;
mod skills;

const SAVE_LAYOUT: &str = r#"
[[format]]
id = "demo"
match = { size = 32 }
endian = "little"

[[format.field]]
path = "flags.count"
at = 0
type = "u8"

[[format.field]]
path = "progress.percent_complete"
at = 4
type = "i32"

[[format.field]]
path = "counters.snapshots"
at = 8
type = "u32"

[[format.array]]
path = "tags"
at = 12
count = { field = "flags.count" }
stride = 1
element = { type = "u8" }

[[format.array]]
path = "jumps"
at = 16
count = 2
stride = 2
element = { fields = [ { path = "completed", at = 0, type = "bool8" }, { path = "found", at = 1, type = "bool8" } ] }
"#;

const PROGRESS: &str = r#"
[game_percent]
field = "progress.percent_complete"

[[category]]
id = "tags"
name = "Tags"
items = { count = 4, id_format = "tag-{:02}" }
state = { array = "tags", equals = 255 }

[[category]]
id = "snapshots"
name = "Snapshots"
items = { count = 5, id_format = "snapshot-{:02}" }
state = { count_field = "counters.snapshots" }

[[category]]
id = "jumps"
name = "Jumps"
items = { count = 2, id_format = "jump-{:02}" }
state = { array = "jumps", field = "completed" }
"#;

fn annotated_save() -> crate::AnnotatedLayout
{
    let bytes = vec![
        2, 0, 0, 0, 10, 0, 0, 0, 3, 0, 0, 0, 255, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0,
    ];
    let layout = parse_save_layout(SAVE_LAYOUT).expect("save layout parses");
    let save_format = layout.match_file("save.demo", 32).expect("format matches");
    return save_format.interpret(&bytes).expect("interpret save");
}

#[test]
fn progress_evaluates_categories_unknown_items_and_manual_marks()
{
    let layout = parse_progress(PROGRESS).expect("progress layout parses");
    let annotated = annotated_save();
    let report = evaluate_progress(&layout, &annotated, &ManualMarks::default());

    assert_eq!(report.game_percent, Some(serde_json::json!(10)));
    assert_eq!(report.categories.len(), 3);

    let tags = report.categories.first().expect("tags category");
    assert_eq!(tags.id, "tags");
    assert_eq!(tags.done, 1);
    assert_eq!(tags.missing, 1);
    assert_eq!(tags.unknown, 2);
    assert_eq!(tags.total, 4);
    assert_eq!(format!("{:.2}", tags.percent), "25.00");
    let missing_ids: Vec<&str> = tags.missing_items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(missing_ids, vec!["tag-01"]);
    let unknown_ids: Vec<&str> = tags.unknown_items.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(unknown_ids, vec!["tag-02", "tag-03"]);

    let snapshots = report.categories.get(1).expect("snapshots category");
    assert_eq!(snapshots.done, 3);
    assert_eq!((snapshots.missing, snapshots.unknown), (2, 0), "how many are left is known, which ones is not");
    assert_eq!(snapshots.total, 5);
    assert_eq!(snapshots.count, Some(3));
    assert_eq!(
        snapshots.unknown_reason.as_deref(),
        Some("the save stores only a count")
    );
    assert_eq!(format!("{:.2}", snapshots.percent), "60.00");
    assert!(snapshots.missing_items.is_empty());
    let unknown_ids: Vec<&str> = snapshots
        .unknown_items
        .iter()
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(
        unknown_ids,
        vec!["snapshot-00", "snapshot-01", "snapshot-02", "snapshot-03", "snapshot-04"]
    );

    let jumps = report.categories.get(2).expect("jumps category");
    assert_eq!(jumps.done, 1);
    assert_eq!(jumps.missing, 1);
    assert_eq!(jumps.total, 2);
    assert_eq!(format!("{:.2}", jumps.percent), "50.00");

    assert_eq!(format!("{:.2}", report.true_percent_by_item), "45.45");
    assert_eq!(format!("{:.2}", report.true_percent_by_category), "45.00");

    let mut marks = ManualMarks::default();
    marks.mark("tags", "tag-02", true);
    marks.mark("tags", "tag-00", false);
    let marked = evaluate_progress(&layout, &annotated, &marks);
    let tags = marked.categories.first().expect("tags category");
    assert_eq!(tags.done, 2);
    assert_eq!(tags.unknown, 1);
    assert_eq!(tags.missing, 1);
    // The save has its own word on the other one, and that goes before the mark.
    assert_eq!(["tag-02", "tag-00"].map(|item| return marked.is_marked_by_hand("tags", item)), [true, false]);
}

#[test]
fn progress_refuses_unknown_keys_and_invalid_state_expressions()
{
    let unknown_key = r#"
[[category]]
id = "tags"
name = "Tags"
mystery = 1
items = { count = 1, id_format = "tag-{:02}" }
state = { array = "tags" }
"#;
    let error = parse_progress(unknown_key).expect_err("unknown key is refused");
    assert!(error.to_string().contains("mystery"), "{error}");

    let empty_state = r#"
[[category]]
id = "tags"
name = "Tags"
items = { count = 1, id_format = "tag-{:02}" }
state = {}
"#;
    let error = parse_progress(empty_state).expect_err("empty state is refused");
    assert!(error.to_string().contains("state needs"), "{error}");

    let bad_format = r#"
[[category]]
id = "tags"
name = "Tags"
items = { count = 1, id_format = "tag" }
state = { array = "tags" }
"#;
    let error = parse_progress(bad_format).expect_err("missing placeholder is refused");
    assert!(error.to_string().contains("placeholder"), "{error}");
}

#[test]
fn progress_item_names_can_count_from_one()
{
    let text = r#"
[[category]]
id = "jumps"
name = "Jumps"
items = { count = 2, id_format = "jump-{:02}", name_format = "Jump {n}" }
state = { count_field = "jumps" }
"#;
    let progress = parse_progress(text).expect("the checklist parses");
    let items: Vec<(&str, &str)> = progress
        .categories
        .iter()
        .flat_map(|category| return &category.items)
        .map(|item| return (item.id.as_str(), item.name.as_str()))
        .collect();
    assert_eq!(items, [("jump-00", "Jump 1"), ("jump-01", "Jump 2")]);
}

#[test]
fn progress_extracts_percent_from_title_text_without_categories()
{
    let layout_text = r#"
[[format]]
id = "v"
match = { size = 128 }
endian = "big"

[[format.field]]
path = "header.title"
at = 0
type = "utf16le"
length = 128

[[format.field]]
path = "header.played"
at = 124
type = "u32"
"#;
    let progress_text = r#"
[game_percent]
field = "header.title"
extract = "percent"
[save_name]
field = "header.title"
before = " ("
[play_time]
field = "header.played"
unit = "ms"
"#;
    let title = "(Autosave) Target Practice (20.5%) - 12/12/26 00:27:47";
    let mut bytes = vec![0u8; 128];
    for (index, unit) in title.encode_utf16().enumerate()
    {
        let offset = index * 2;
        let end = offset.checked_add(2).expect("range end fits");
        bytes
            .get_mut(offset..end)
            .expect("test buffer range")
            .copy_from_slice(&unit.to_le_bytes());
    }
    bytes.get_mut(124..).expect("test buffer range").copy_from_slice(&27_681_757_u32.to_be_bytes());
    let layout = parse_save_layout(layout_text).expect("layout parses");
    let save_format = layout.match_file("save.v", 128).expect("format matches");
    let annotated = save_format.interpret(&bytes).expect("interpret");
    let progress = parse_progress(progress_text).expect("percent-only progress parses");
    assert!(progress.categories.is_empty());
    let report = evaluate_progress(&progress, &annotated, &ManualMarks::default());
    assert_eq!(report.game_percent, Some(serde_json::json!(20.5)));
    assert!(parse_progress("[game_percent]\nfield = \"x\"\nextract = \"bogus\"").is_err());
    assert!(parse_progress("[play_time]\nfield = \"x\"\nunit = \"h\"").is_err());
    assert_eq!(report.save_name.as_deref(), Some("(Autosave) Target Practice"));
    assert_eq!(report.played_text().as_deref(), Some("7 h 41 min"));
}

#[test]
fn what_is_closed_at_the_hour_of_the_save_says_when_it_opens()
{
    let layout_text = r#"
[[format]]
id = "v"
match = { size = 4 }
endian = "little"

[[format.field]]
path = "clock.hour"
at = 0
type = "u8"

[[format.field]]
path = "clock.minute"
at = 1
type = "u8"

[[format.field]]
path = "met"
at = 2
type = "u8"
"#;
    let progress_text = r#"
[[category]]
id = "dates"
name = "Dates"
item = [
    { id = "ann", name = "Ann", state = { field = "met", equals = 1 } },
    { id = "bea", name = "Bea", state = { field = "met", equals = 2 } },
]
"#;
    let story_text = r#"
[clock]
hour = "clock.hour"
minute = "clock.minute"

[[available]]
items = ["dates/ann"]
hours = ["20:00", "6:00"]

[[available]]
items = ["dates/bea"]
after = ["dates/ann"]
hours = ["9:00", "17:00"]
"#;
    let mut progress = parse_progress(progress_text).expect("the checklist parses");
    progress.story = Some(story::parse_story(story_text, &progress).expect("the story parses"));
    let layout = parse_save_layout(layout_text).expect("the layout parses");
    let told_at = |hour: u8, date: &str| {
        let annotated = layout.match_file("save.v", 4).expect("the format matches").interpret(&[hour, 5, 0, 0]).expect("the save is read");
        let story = evaluate_progress(&progress, &annotated, &ManualMarks::default()).story.expect("the package has a story");
        let standing = story.of("dates", date).expect("nobody is met yet");
        return (standing.hint(), standing.facts.in_words());
    };
    let told = |hint: Option<&str>, words: &str| return (hint.map(str::to_string), Some(words.to_string()));
    assert_eq!(told_at(12, "ann"), told(Some("opens at 20:00"), "Time: 20:00 to 6:00, but this save goes on at 12:05."));
    assert_eq!(told_at(23, "ann"), told(None, "Time: 20:00 to 6:00, and this save goes on at 23:05."));
    assert_eq!(told_at(77, "ann"), told(None, "Time: 20:00 to 6:00."), "77 is no hour");
    assert_eq!(told_at(12, "bea").1.as_deref(), Some("Time: 9:00 to 17:00."), "she cannot be met at any hour yet");
}

#[test]
fn progress_refuses_duplicate_item_ids()
{
    let items = vec![
        crate::progress::schema::ProgressItem {
            id: "same".to_string(),
            name: "First".to_string(),
        },
        crate::progress::schema::ProgressItem {
            id: "same".to_string(),
            name: "Second".to_string(),
        },
    ];
    let error = super::items::validate_items("demo", items)
        .expect_err("duplicate item ids are refused");
    assert!(error.to_string().contains("duplicate item id"), "{error}");
    assert!(error.to_string().contains("same"), "{error}");
}

const TRACKED_LAYOUT: &str = r#"
[[format]]
id = "tracked"
match = { size = 64 }
endian = "little"

[[format.array]]
path = "stat"
at = 0
count = 4
stride = 4
element = { type = "f32" }

[[format.array]]
path = "word"
at = 16
count = 4
stride = 4
element = { type = "u32" }

[[format.array]]
path = "entity"
at = 32
count = 4
stride = 4
element = { fields = [ { path = "generation", at = 0, type = "u16" }, { path = "kind", at = 2, type = "u8" }, { path = "weight", at = 3, type = "u8" } ] }

[[format.field]]
path = "relics"
at = 48
type = "u32"
"#;

const TRACKED_PROGRESS: &str = r#"
[game_percent]
field = "stat[0]"
total_field = "stat[1]"

[[category]]
id = "chapters"
name = "Chapters"
counts_toward_game_percent = true
item = [
    { id = "arrival", name = "Arrival", state = { field = "word[0]", at_least = 1 } },
    { id = "heist", name = "The Heist", state = { field = "word[0]", at_least = 3 } },
]

[[category]]
id = "relics"
name = "Relics"
items = { count = 3, id_format = "relic-{}" }
state = { handles = "word", first = 1, into = "entity", generation = "generation", removed = { field = "kind", equals = 0 }, verify_count = "relics" }

[[category]]
id = "outposts"
name = "Outposts"
item = [
    { id = "north", name = "North", state = { field = "entity[1].weight", exceeds = ["entity[0].weight", "entity[2].weight"] } },
    { id = "south", name = "South", state = { field = "entity[0].weight", exceeds = ["entity[1].weight"] } },
]

[[category]]
id = "loads"
name = "Loads"
item = [
    { id = "eight", name = "Eight together", state = { sum = ["entity[0].weight", "entity[2].weight"], at_least = 8 }, amount = { called = "tons" } },
    { id = "nine", name = "Nine together", state = { sum = ["entity[0].weight", "entity[2].weight"], at_least = 9 }, amount = { called = "tons" } },
    { id = "light", name = "Three or less", state = { field = "entity[0].weight", at_most = 3 } },
    { id = "lighter", name = "Two or less", state = { field = "entity[0].weight", at_most = 2 } },
    { id = "between", name = "Two to three", state = { field = "entity[0].weight", at_least = 2, at_most = 3 } },
    { id = "above", name = "Four to nine", state = { field = "entity[0].weight", at_least = 4, at_most = 9 } },
    { id = "either", name = "One way or the other", state = { any_of = [ { field = "entity[0].weight", equals = 9 }, { field = "entity[2].weight", equals = 5 } ] } },
    { id = "neither", name = "Neither way", state = { any_of = [ { field = "entity[0].weight", equals = 9 }, { field = "entity[2].weight", equals = 9 } ] } },
    { id = "untold", name = "One way that the save lacks", state = { any_of = [ { field = "entity[0].weight", equals = 9 }, { field = "entity[7].weight", equals = 9 } ] } },
]
"#;

/// Points, chapters passed and the save's own relic count for one save.
fn tracked_report(points: f32, chapters: u32, relics: u32) -> ProgressReport
{
    let mut bytes = Vec::new();
    for value in [points, 8.0, 0.0, 0.0]
    {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    // Relic handles: generation 2 of slots 0, 1 and 2.
    for word in [chapters, 0x0002_0000, 0x0002_0001, 0x0002_0002]
    {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    // Slot 0 still holds its relic, slot 1 is empty, slot 2 was used again.
    bytes.extend_from_slice(&[2, 0, 5, 3, 2, 0, 0, 9, 3, 0, 5, 5, 0, 0, 0, 0]);
    bytes.extend_from_slice(&relics.to_le_bytes());
    bytes.resize(64, 0);
    let layout = parse_save_layout(TRACKED_LAYOUT).expect("tracked layout parses");
    let save_format = layout.match_file("save.tracked", 64).expect("format matches");
    let annotated = save_format.interpret(&bytes).expect("interpret");
    let progress = parse_progress(TRACKED_PROGRESS).expect("tracked progress parses");
    return evaluate_progress(&progress, &annotated, &ManualMarks::default());
}

fn category_named<'a>(report: &'a ProgressReport, id: &str) -> &'a report::CategoryProgress
{
    return report
        .categories
        .iter()
        .find(|category| return category.id == id)
        .expect("category present");
}

#[test]
fn progress_reads_a_state_per_item_and_a_share_of_the_games_total()
{
    let report = tracked_report(1.0, 2, 2);
    assert_eq!(report.game_percent, Some(serde_json::json!(12.5)));
    let chapters = category_named(&report, "chapters");
    assert_eq!(chapters.item_states, vec![Some(true), Some(false)]);
    assert_eq!(chapters.unknown_reason, None);
    let relics = category_named(&report, "relics");
    assert_eq!(
        relics.item_states,
        vec![Some(false), Some(true), Some(true)],
        "an emptied slot and a reused slot both mean the relic is gone"
    );
    assert_eq!(relics.count, Some(2));
    let outposts = category_named(&report, "outposts");
    assert_eq!(
        outposts.item_states,
        vec![Some(true), Some(false)],
        "9 exceeds 3 + 5, and 3 does not exceed 9"
    );
    let loads = category_named(&report, "loads");
    assert_eq!(
        loads.item_states,
        vec![Some(true), Some(false), Some(true), Some(false), Some(true), Some(false), Some(true), Some(false), None],
        "3 and 5 are 8 together, 3 lies between 2 and 3, and one way is enough"
    );
}

/// A state of several fields or ways that is not whole is refused, and says why.
#[test]
fn a_state_of_several_parts_needs_two_of_them_and_no_other_key()
{
    let whole = r#"sum = ["entity[0].weight", "entity[2].weight"], at_least = 8 }"#;
    for (broken, reason) in [
        (r#"sum = ["entity[0].weight"], at_least = 8 }"#, "`sum` needs two fields"),
        (r#"sum = ["entity[0].weight", "entity[2].weight"] }"#, "`sum` needs two fields"),
        (r#"sum = ["entity[0].weight", "entity[2].weight"], field = "word[0]", at_least = 8 }"#, "takes no other key"),
        (r#"field = "entity[0].weight", equals = 8, at_most = 9 }"#, "`equals` beside `at_least` or `at_most`"),
        (r#"any_of = [ { field = "word[0]" } ] }"#, "`any_of` needs two states"),
        (r#"any_of = [ { field = "word[0]" }, { count_field = "relics" } ] }"#, "`any_of` needs two states"),
    ]
    {
        let text = TRACKED_PROGRESS.replace(whole, broken);
        assert_ne!(text, TRACKED_PROGRESS);
        let refused = parse_progress(&text).expect_err(broken).to_string();
        assert!(refused.contains(reason), "{broken}: {refused}");
    }
}

#[test]
fn progress_reports_items_unknown_when_the_saves_own_count_disagrees()
{
    let report = tracked_report(1.0, 2, 3);
    let relics = category_named(&report, "relics");
    assert_eq!(relics.item_states, vec![None, None, None]);
    assert_eq!((relics.done, relics.missing, relics.unknown), (3, 0, 0), "the count is the game's own");
    assert_eq!(
        relics.unknown_reason.as_deref(),
        Some("the save counts 3 done, but 2 items read as done")
    );
    assert_eq!(
        category_named(&report, "chapters").item_states,
        vec![Some(true), Some(false)],
        "another category's count does not affect this one"
    );
}

#[test]
fn progress_withholds_awards_that_do_not_add_up_to_the_games_figure()
{
    let report = tracked_report(4.0, 2, 2);
    assert_eq!(report.game_percent, Some(serde_json::json!(50.0)));
    let chapters = category_named(&report, "chapters");
    assert_eq!(chapters.item_states, vec![None, None]);
    assert_eq!((chapters.done, chapters.unknown), (0, 2));
    assert_eq!(
        chapters.unknown_reason.as_deref(),
        Some("the game records 4 points of progress, but 1 read as done")
    );
    assert_eq!(
        category_named(&report, "relics").done,
        2,
        "a category that is not part of the game's figure keeps its states"
    );
}

#[test]
fn progress_refuses_contradictory_item_states()
{
    let refused = |body: &str, reason: &str| {
        let text = format!("[[category]]\nid = \"c\"\nname = \"C\"\n{body}\n");
        let error = parse_progress(&text).expect_err("contradictory state is refused");
        assert!(error.to_string().contains(reason), "{body}: {error}");
    };
    refused("state = { array = \"a\" }", "needs either `items` or");
    refused("item = [ { id = \"x\", name = \"X\" } ]", "has an item without a state");
    refused(
        "item = [ { id = \"x\", name = \"X\", state = { field = \"f\", first = 1 } } ]",
        "`first` belongs to",
    );
    refused(
        "items = { count = 1, id_format = \"{}\" }\nstate = { handles = \"h\", into = \"e\" }",
        "handles state needs",
    );
    refused(
        "items = { count = 1, id_format = \"{}\" }\nstate = { field = \"n\", in_order = true }",
        "`in_order` and `order` belong to a `count_field` state",
    );
    refused(
        "items = { count = 1, id_format = \"{}\" }\nstate = { count_field = \"n\", verify_count = \"n\" }",
        "count_field state takes no other state keys",
    );
    let refused_state = |state: &str, reason: &str| {
        refused(&format!("item = [ {{ id = \"x\", name = \"X\", state = {{ {state} }} }} ]"), reason);
    };
    refused_state(
        "array = \"a\", where = { field = \"k\", equals = 1 }",
        "`where` needs its own `field` and the `field` to read",
    );
    refused_state(
        "field = \"f\", where = { field = \"k\", equals = 1 }",
        "belong to an `array` state",
    );
    refused_state(
        "array = \"a\", field = \"f\", where = { field = \"k\", equals = 1.5 }",
        "cannot compare a float",
    );
    refused_state("array = \"a\", contains = 1, field = \"f\"", "`contains` takes only `array`");
    refused_state("array = \"a\", contains = 1, first = 2", "take no `first`");
    refused_state("field = \"f\", gone = true", "`gone` belongs to a `where` state");
    refused_state(
        "array = \"a\", field = \"f\", where = { field = \"k\", first = 1 }",
        "`where.first` numbers every item",
    );
    refused(
        "items = { count = 2, id_format = \"{}\" }\nstate = { array = \"a\", field = \"f\", where = { field = \"k\", equals = 1, first = 1 } }",
        "belong to that item's state",
    );
    refused(
        "items = { count = 2, id_format = \"{}\" }\nstate = { array = \"a\", field = \"f\", where = { field = \"k\" } }",
        "`where` needs one of `equals`, `any`",
    );
    refused_state(
        "array = \"a\", field = \"f\", where = { field = \"k\", any = [1] }, gone = true",
        "`where` needs one of `equals`, `any`",
    );
    refused_state(
        "array = \"a\", field = \"f\", where = { field = \"k\", any = [] }",
        "`where` needs one of `equals`, `any`",
    );
    refused(
        "item = [ { id = \"x\", name = \"X\", state = { field = \"f\" }, optional = true } ]",
        "needs a `where` state",
    );
    for companion in ["../side.dat", "a\\\\b", "C:x", "..", ""]
    {
        refused(
            &format!("companion = \"{companion}\"\nitems = {{ count = 1, id_format = \"{{}}\" }}\nstate = {{ field = \"f\" }}"),
            "needs a plain file name as `companion`",
        );
    }
    refused(
        "items = { count = 2, id_format = \"{}\" }\nstate = { array = \"a\", contains = 1 }",
        "belong to that item's state",
    );
    refused(
        "counts_toward_game_percent = true\nitem = [ { id = \"x\", name = \"X\", state = { field = \"f\" } } ]",
        "that is not declared",
    );
}

#[test]
fn the_games_percentage_reads_with_two_decimals_at_most()
{
    let progress = parse_progress(PROGRESS).expect("the checklist parses");
    let mut report = evaluate_progress(&progress, &annotated_save(), &ManualMarks::default());
    for (stored, text) in [
        (serde_json::json!(100), "100"),
        (serde_json::json!(48.6), "48.6"),
        (serde_json::json!(11.715_115_547_180_176), "11.72"),
        (serde_json::json!(0), "0"),
    ]
    {
        report.game_percent = Some(stored);
        assert_eq!(report.game_percent_text().as_deref(), Some(text));
    }
}

#[test]
fn a_save_belongs_to_one_of_the_stories_of_a_game_with_episodes()
{
    let layout = parse_save_layout("[[format]]\nid = \"demo\"\nmatch = { size = 1 }\nendian = \"little\"\n[[format.field]]\npath = \"story\"\nat = 0\ntype = \"u8\"")
        .expect("layout parses");
    let campaigns = "[[campaign]]\nname = \"The Game\"\ncolor = \"#102030\"\nwhen = { field = \"story\", equals = 1 }\n\
                     [[campaign]]\nname = \"The Episode\"\ncolor = \"#FF8000\"\nwhen = { field = \"story\", equals = 2 }\n\
                     [game_percent]\nfield = \"story\"";
    let progress = parse_progress(campaigns).expect("campaigns parse");
    let campaign_of = |story: u8| {
        let annotated = layout.match_file("save", 1).expect("format matches").interpret(&[story]).expect("interpret");
        return evaluate_progress(&progress, &annotated, &ManualMarks::default()).campaign;
    };
    let episode = campaign_of(2).expect("a save of the episode");
    assert_eq!((episode.name.as_str(), episode.color, episode.order), ("The Episode", [255, 128, 0], 1));
    assert_eq!(campaign_of(3), None, "a save of neither");
    for (from, to) in [("The Episode", "The Game"), ("#FF8000", "orange")]
    {
        assert!(parse_progress(&campaigns.replace(from, to)).is_err(), "{to}");
    }
}
