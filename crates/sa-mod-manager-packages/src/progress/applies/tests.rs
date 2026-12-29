use crate::parse_save_layout;
use crate::progress::story::parse_story;
use crate::progress::{ManualMarks, evaluate_progress, parse_progress};
use crate::save_layout::annotated::AnnotatedLayout;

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

const WORDING: &str = r#"
[[wording]]
when = { field = "header.edition", equals = 2 }
names = { "both/only" = "Something else" }
"#;

#[test]
fn an_item_goes_by_the_name_that_the_game_of_the_save_has_for_it()
{
    let name = |edition: u32| {
        let layout = parse_progress(&format!("{PROGRESS}{WORDING}")).expect("progress parses").for_save(&save(edition, 10.0, 25.0));
        let both = layout.categories.into_iter().find(|category| return category.id == "both");
        return both.and_then(|both| return both.items.into_iter().next()).map(|item| return item.name);
    };
    assert_eq!(name(1).as_deref(), Some("Only"));
    assert_eq!(name(2).as_deref(), Some("Something else"));

    let refused = |from: &str, to: &str| {
        let wording = WORDING.replace(from, to);
        return parse_progress(&format!("{PROGRESS}{wording}")).expect_err("it is refused").to_string();
    };
    assert!(refused("both/only", "both/other").contains("which is no item"));
    assert!(refused("Something else", " ").contains("no name for `both/only`"));
}

const FEAT: &str = r#"
[[category]]
id = "feats"
name = "Feats"
item = [
    { id = "mission", name = "A mission", state = { field = "stats.first_figure", at_least = 1 } },
    { id = "feat", name = "A feat", state = { field = "stats.second_figure", at_least = 1 } },
    { id = "tale", name = "A tale", state = { field = "stats.second_figure", at_least = 2 } },
    { id = "other-tale", name = "Another tale", state = { field = "stats.second_figure", at_least = 3 } },
]
"#;

const WHEN_IT_OPENS: &str = r#"
[[available]]
items = ["feats/mission"]
[[available]]
items = ["feats/feat"]
[[available]]
items = ["feats/feat"]
only_for = { field = "header.edition", equals = 2 }
after = ["feats/mission"]
[[available]]
items = ["feats/tale", "feats/other-tale"]
reward = "A hat"
note = "Ask the tailor."
[[wording]]
when = { field = "header.edition", equals = 2 }
text = [{ items = ["feats/tale"], reward = "A coat", note = "" }]
"#;

/// What the report of a save of this edition says of a feat.
fn told(edition: u32, feat: &str, what: &str) -> Option<String>
{
    let mut layout = parse_progress(FEAT).expect("progress parses");
    layout.story = Some(parse_story(WHEN_IT_OPENS, &layout).expect("the story parses"));
    let annotated = save(edition, 0.0, 0.0);
    let report = evaluate_progress(&layout.for_save(&annotated), &annotated, &ManualMarks::default());
    let report = serde_json::to_value(report).expect("the report is written");
    return report.pointer(&format!("/story/items/feats~1{feat}/{what}")).and_then(serde_json::Value::as_str).map(str::to_string);
}

#[test]
fn a_feat_opens_as_the_game_of_the_save_has_it()
{
    assert_eq!(told(1, "feat", "state").as_deref(), Some("now"), "the rule of the other edition says nothing here");
    assert_eq!(told(2, "feat", "state").as_deref(), Some("later"), "it takes the place of the rule for all");
}

#[test]
fn a_feat_brings_what_the_game_of_the_save_gives()
{
    let texts = |edition: u32, feat: &str| return [told(edition, feat, "reward"), told(edition, feat, "note")];
    let stock = [Some("A hat".to_string()), Some("Ask the tailor.".to_string())];
    assert_eq!(texts(1, "tale"), stock);
    assert_eq!(texts(2, "tale"), [Some("A coat".to_string()), None]);
    assert_eq!(texts(2, "other-tale"), stock, "it shares its time with the one that reads otherwise");

    let progress = parse_progress(FEAT).expect("progress parses");
    let without = WHEN_IT_OPENS.replace(", reward = \"A coat\", note = \"\"", "");
    let refused = parse_story(&without, &progress).expect_err("it says nothing").to_string();
    assert!(refused.contains("neither a reward nor a note for `feats/tale`"), "{refused}");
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
fn a_count_says_how_many_are_left()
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
    assert_eq!(states(11.0), (11, 29, 0));
}

#[test]
fn an_unknown_key_in_a_condition_is_refused()
{
    let text = PROGRESS.replace("equals = 1 }\n[[game_percent]]", "equals = 1, at = 4 }\n[[game_percent]]");
    let error = parse_progress(&text).expect_err("unknown key").to_string();
    assert!(error.contains("game_percent") && error.contains("at"), "{error}");
}
