use super::*;
use crate::capabilities::parse_save_layout;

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

fn annotated_save() -> crate::capabilities::AnnotatedLayout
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
    assert_eq!(snapshots.missing, 0);
    assert_eq!(snapshots.unknown, 5);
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
"#;
    let progress_text = r#"
[game_percent]
field = "header.title"
extract = "percent"
"#;
    let title = "Target Practice (20.5%) - 12/12/26 00:27:47";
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
    let layout = parse_save_layout(layout_text).expect("layout parses");
    let save_format = layout.match_file("save.v", 128).expect("format matches");
    let annotated = save_format.interpret(&bytes).expect("interpret");
    let progress = parse_progress(progress_text).expect("percent-only progress parses");
    assert!(progress.categories.is_empty());
    let report = evaluate_progress(&progress, &annotated, &ManualMarks::default());
    assert_eq!(report.game_percent, Some(serde_json::json!(20.5)));
    assert!(parse_progress("[game_percent]\nfield = \"x\"\nextract = \"bogus\"").is_err());
}

#[test]
fn progress_refuses_duplicate_item_ids()
{
    let items = vec![
        crate::capabilities::progress::schema::ProgressItem {
            id: "same".to_string(),
            name: "First".to_string(),
        },
        crate::capabilities::progress::schema::ProgressItem {
            id: "same".to_string(),
            name: "Second".to_string(),
        },
    ];
    let error = super::items::validate_items("demo", items)
        .expect_err("duplicate item ids are refused");
    assert!(error.to_string().contains("duplicate item id"), "{error}");
    assert!(error.to_string().contains("same"), "{error}");
}
