use crate::capabilities::parse_save_layout;
use crate::capabilities::progress::{ManualMarks, evaluate_progress, parse_progress};
use crate::capabilities::save_layout::annotated::AnnotatedLayout;

const LAYOUT: &str = r#"
[[format]]
id = "shared"
match = { size = 12 }
endian = "little"
[[format.field]]
path = "header.edition"
at = 0
type = "u32"
[[format.field]]
path = "stats.first_figure"
at = 4
type = "f32"
[[format.field]]
path = "stats.second_figure"
at = 8
type = "f32"
"#;

const PROGRESS: &str = r#"
[[game_percent]]
field = "stats.first_figure"
when = { field = "header.edition", equals = 1 }
[[game_percent]]
field = "stats.second_figure"
when = { field = "header.edition", equals = 2 }
[[category]]
id = "first"
name = "First edition's jumps"
when = { field = "header.edition", equals = 1 }
items = { count = 40, id_format = "first-{:02}" }
state = { count_field = "stats.first_figure" }
[[category]]
id = "second"
name = "Second edition's wars"
when = { field = "header.edition", equals = 2 }
items = { count = 25, id_format = "second-{:02}" }
state = { count_field = "stats.second_figure" }
[[category]]
id = "both"
name = "Both editions"
item = [ { id = "only", name = "Only", state = { field = "header.edition", at_least = 1 } } ]
"#;

fn save(edition: u32, first: f32, second: f32) -> AnnotatedLayout
{
    let mut bytes = edition.to_le_bytes().to_vec();
    bytes.extend(first.to_le_bytes());
    bytes.extend(second.to_le_bytes());
    let layout = parse_save_layout(LAYOUT).expect("layout parses");
    let format = layout.match_file("any.save", 12).expect("format matches");
    return format.interpret(&bytes).expect("interpret save");
}

fn category_ids(edition: u32) -> Vec<String>
{
    let annotated = save(edition, 10.0, 25.0);
    let layout = parse_progress(PROGRESS).expect("progress parses").for_save(&annotated);
    return layout.categories.into_iter().map(|category| return category.id).collect();
}

#[test]
fn a_save_gets_only_the_categories_of_the_game_that_wrote_it()
{
    assert_eq!(category_ids(1), ["first", "both"]);
    assert_eq!(category_ids(2), ["second", "both"]);
    assert_eq!(category_ids(3), ["both"]);
}

#[test]
fn the_completion_figure_is_the_one_kept_by_the_saves_own_game()
{
    let figure = |edition: u32| {
        let annotated = save(edition, 10.0, 25.0);
        let layout = parse_progress(PROGRESS).expect("progress parses").for_save(&annotated);
        return evaluate_progress(&layout, &annotated, &ManualMarks::default()).game_percent;
    };
    assert_eq!(figure(1), Some(serde_json::json!(10.0)));
    assert_eq!(figure(2), Some(serde_json::json!(25.0)));
    assert_eq!(figure(3), None);
}

#[test]
fn a_count_names_the_items_only_when_it_is_none_or_all()
{
    let states = |first: f32| {
        let annotated = save(1, first, 0.0);
        let layout = parse_progress(PROGRESS).expect("progress parses").for_save(&annotated);
        let report = evaluate_progress(&layout, &annotated, &ManualMarks::default());
        let category = report.categories.into_iter().next().expect("first category");
        return (category.done, category.missing, category.unknown);
    };
    assert_eq!(states(0.0), (0, 40, 0));
    assert_eq!(states(40.0), (40, 0, 0));
    assert_eq!(states(11.0), (11, 0, 40));
}

#[test]
fn an_unknown_key_in_a_condition_is_refused()
{
    let text = PROGRESS.replace("equals = 1 }\n[[game_percent]]", "equals = 1, at = 4 }\n[[game_percent]]");
    let error = parse_progress(&text).expect_err("unknown key").to_string();
    assert!(error.contains("game_percent") && error.contains("at"), "{error}");
}
