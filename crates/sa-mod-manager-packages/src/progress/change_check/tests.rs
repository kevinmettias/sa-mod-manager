use super::*;
use crate::parse_save_layout;
use super::super::story::parse_story;

const LAYOUT: &str = r#"
[[format]]
id = "demo"
match = { size = 16 }
endian = "little"

[[format.array]]
path = "done"
at = 0
count = 8
stride = 1
element = { type = "u8" }

[[format.field]]
path = "health"
at = 8
type = "u8"

[[format.field]]
path = "max_health"
at = 9
type = "u8"
"#;

const PROGRESS: &str = r#"
[[category]]
id = "story"
name = "Missions"
mark = { never = "the scripts go on with it" }
item = [
    { id = "first", name = "The First", state = { field = "done[0]", equals = 1 }, mark = { done = 1, undone = 0 } },
    { id = "second", name = "The Second", state = { field = "done[1]", equals = 1 }, mark = { done = 1, undone = 0 } },
    { id = "third", name = "The Third", state = { field = "done[2]", equals = 1 } },
]

[[category]]
id = "side"
name = "Side Jobs"
item = [
    { id = "races", name = "Races", state = { field = "done[3]", equals = 1 } },
    { id = "school", name = "School", state = { field = "done[4]", equals = 1 }, early = "its phone call never comes then" },
    { id = "tag", name = "Tag", state = { field = "done[5]", equals = 1 }, early = { level = "fine" } },
    { id = "casino", name = "Casino", state = { field = "done[6]", equals = 1 }, early = { level = "stops", reason = "the game waits for a door for ever" } },
    { id = "date", name = "Date", state = { field = "done[7]", equals = 1 } },
]

[[field_rule]]
field = "health"
at_most_field = "max_health"
level = "note"
reason = "the game cuts it off"
"#;

const STORY: &str = r#"
[[available]]
items = ["story/first", "story/second", "story/third"]
in_order = true

[[available]]
items = ["side/races", "side/school", "side/tag", "side/casino"]
after = ["story/second"]

[[available]]
items = ["side/date"]
until = ["story/third"]
"#;

fn save(done: [u8; 8], health: u8) -> AnnotatedLayout
{
    let mut bytes = [0u8; 16];
    for (byte, value) in bytes.iter_mut().zip(done.into_iter().chain([health, 100]))
    {
        *byte = value;
    }
    let layout = parse_save_layout(LAYOUT).expect("parse the layout");
    return layout.match_file("demo", 16).expect("the format fits").interpret(&bytes).expect("read the save");
}

fn package() -> ProgressLayout
{
    let mut progress = crate::progress::parse_progress(PROGRESS).expect("parse the checklist");
    progress.story = Some(parse_story(STORY, &progress).expect("parse the story"));
    return progress;
}

fn marks(items: &[&str], done: bool) -> Vec<ItemMark>
{
    let split = |key: &&str| {
        let (category, item) = key.split_once('/').expect("a category and an item");
        return ItemMark { category: category.to_string(), item: item.to_string(), done };
    };
    return items.iter().map(split).collect();
}

/// The findings of marking items, as level, change and reasons.
fn found(then: [u8; 8], now: [u8; 8], asked: &[ItemMark]) -> Vec<(FindingLevel, String, String)>
{
    let checked = check_changes(&package(), &save(then, 50), &save(now, 50), AskedChanges { marks: asked, edits: &[] });
    return checked.findings.into_iter().map(|finding| return (finding.level, finding.id, finding.why.join(" "))).collect();
}

/// The one finding of marking items.
fn only(then: [u8; 8], now: [u8; 8], asked: &[ItemMark]) -> (FindingLevel, String, String)
{
    let all = found(then, now, asked);
    let [one] = all.as_slice() else
    {
        panic!("one finding: {all:?}");
    };
    return one.clone();
}

fn finding(level: FindingLevel, id: &str, why: &str) -> (FindingLevel, String, String)
{
    return (level, id.to_string(), why.to_string());
}

const NOTHING: [u8; 8] = [0; 8];

#[test]
fn the_last_link_of_a_chain_alone_is_risky_and_the_whole_chain_is_not()
{
    let alone = only(NOTHING, [0, 0, 1, 0, 0, 0, 0, 1], &marks(&["story/third", "side/date"], true));
    assert_eq!(alone, finding(FindingLevel::Risky, "story/third", "The game offers it only after “The Second”."));
    let all = ["story/first", "story/second", "story/third", "side/date"];
    assert_eq!(found(NOTHING, [1, 1, 1, 0, 0, 0, 0, 1], &marks(&all, true)), Vec::new());
}

#[test]
fn the_package_says_how_bad_it_is_to_have_something_early()
{
    let asked = marks(&["side/races", "side/school", "side/tag", "side/casino"], true);
    let found = found([1, 0, 0, 0, 0, 0, 0, 0], [1, 0, 0, 1, 1, 1, 1, 0], &asked);
    let levels: Vec<(FindingLevel, &str)> = found.iter().map(|(level, id, _)| return (*level, id.as_str())).collect();
    assert_eq!(levels, [(FindingLevel::Stops, "side/casino"), (FindingLevel::Risky, "side/races"), (FindingLevel::Risky, "side/school")]);
    let casino = "The game offers it only after “The Second”. The game waits for a door for ever.";
    assert_eq!(found.first().map(|(_, _, why)| return why.as_str()), Some(casino));
    assert!(found.last().is_some_and(|(_, _, why)| return why.ends_with("Its phone call never comes then.")), "{found:?}");
}

#[test]
fn taking_back_what_others_rest_on_and_closing_what_is_open_are_risky()
{
    // A tag may be done at any time, so it does not count.
    let undone = only([1, 1, 0, 1, 0, 1, 0, 0], [1, 0, 0, 1, 0, 1, 0, 0], &marks(&["story/second"], false));
    let races = "“Races” stays done, and the story asks for this first.";
    assert_eq!(undone, finding(FindingLevel::Risky, "story/second", races));
    let (_, _, closed) = only([1, 1, 0, 0, 0, 0, 0, 0], [1, 1, 1, 0, 0, 0, 0, 0], &marks(&["story/third"], true));
    assert_eq!(closed, "“Date” can no longer be done after it, and would stay missing.");
    // What was missed already is not lost by the change, and can be marked.
    let (level, _, missed) = only([1, 1, 1, 0, 0, 0, 0, 0], [1, 1, 1, 0, 0, 0, 0, 1], &marks(&["side/date"], true));
    assert_eq!((level, missed.as_str()), (FindingLevel::Note, "The game no longer offers it: it ended with “The Third”."));
    let given_up = found([1, 1, 1, 0, 0, 0, 0, 1], [1, 1, 1, 0, 0, 0, 0, 0], &marks(&["side/date"], false));
    assert_eq!(given_up.first().map(|(_, _, why)| return why.as_str()), Some("“Date” cannot be done again in this game."));
}

#[test]
fn what_comes_along_with_a_mark_is_told_once()
{
    // The third mission takes the races along, and both wait for the second one.
    let (_, id, why) = only([1, 0, 0, 0, 0, 0, 0, 0], [1, 0, 1, 1, 0, 0, 0, 0], &marks(&["story/third"], true));
    assert_eq!(id, "story/third");
    assert!(!why.contains("Races"), "{why}");
    // The first one is due, and what it takes along is not.
    let alone = only(NOTHING, [1, 0, 0, 1, 0, 0, 0, 0], &marks(&["story/first"], true));
    let why = "It becomes done along with the marks, and the game offers it only after “The Second”.";
    assert_eq!(alone, finding(FindingLevel::Risky, "side/races", why));
}

#[test]
fn an_edited_field_that_moves_an_item_is_held_against_the_story_as_well()
{
    let edits = [
        EditedField { address: "mission.3".to_string(), fields: vec!["done[2]".to_string()] },
        EditedField { address: "health".to_string(), fields: vec!["health".to_string()] },
    ];
    let asked = AskedChanges { marks: &[], edits: &edits };
    let checked = check_changes(&package(), &save(NOTHING, 50), &save([0, 0, 1, 0, 0, 0, 0, 0], 120), asked);
    assert_eq!(checked.items.len(), 1);
    let [risky, note, ..] = checked.findings.as_slice() else
    {
        panic!("two findings: {:?}", checked.findings);
    };
    assert_eq!((risky.level, risky.id.as_str(), risky.what.as_str()), (FindingLevel::Risky, "mission.3", "mission.3"));
    assert!(risky.why.iter().any(|why| return why.contains("the scripts go on with it")), "{risky:?}");
    assert!(risky.why.iter().any(|why| return why.contains("only after “The Second”")), "{risky:?}");
    assert_eq!((note.level, note.id.as_str()), (FindingLevel::Note, "health"));
    assert_eq!(note.why, ["120 is above 100: the game cuts it off."]);
}

#[test]
fn the_package_says_how_much_an_edit_by_hand_matters()
{
    let strict = PROGRESS.replace("mark = { never = \"the scripts go on with it\" }", "mark = { never = \"the scripts go on with it\", by_hand = \"stops\" }");
    let mut progress = crate::progress::parse_progress(&strict).expect("parse the checklist");
    progress.story = Some(parse_story(STORY, &progress).expect("parse the story"));
    let edits = [EditedField { address: "mission.3".to_string(), fields: vec!["done[2]".to_string()] }];
    let asked = AskedChanges { marks: &[], edits: &edits };
    let checked = check_changes(&progress, &save([1, 1, 0, 0, 0, 0, 0, 0], 50), &save([1, 1, 1, 0, 0, 0, 0, 0], 50), asked);
    let worst = checked.findings.first().expect("something is found");
    assert_eq!((worst.level, worst.id.as_str()), (FindingLevel::Stops, "mission.3"));
    let alone = strict.replace("never = \"the scripts go on with it\", ", "done = 1, ");
    assert!(crate::progress::parse_progress(&alone).expect_err("nothing to say it of").to_string().contains("`by_hand` stands beside"));
}

#[test]
fn numbers_of_a_script_that_may_be_another_one_are_risky_to_change()
{
    let counted = PROGRESS.replacen("name = \"Missions\"", "name = \"Missions\"\ncounts_toward_game_percent = true", 1);
    let progress = crate::progress::parse_progress(&format!("[game_percent]\nfield = \"health\"\n{counted}")).expect("the checklist is valid");
    let found = |done: [u8; 8], (now, health): ([u8; 8], u8), asked: AskedChanges<'_>| {
        let findings = check_changes(&progress, &save(done, health), &save(now, health), asked).findings;
        return findings.into_iter().map(|finding| return (finding.level, finding.id, finding.why.concat())).collect::<Vec<_>>();
    };
    let why = "The game records 7 points of progress, but 1 read as done, so this may be the script of a mod, which can keep something else in this number.";
    let one = [1, 0, 0, 0, 0, 0, 0, 0];
    let and_date = [1, 0, 0, 0, 0, 0, 0, 1];
    let date = marks(&["side/date"], true);
    let marked = AskedChanges { marks: &date, edits: &[] };
    assert_eq!(found(one, (and_date, 7), marked), [finding(FindingLevel::Risky, "side/date", why)]);
    let edits = [EditedField { address: "the date".to_string(), fields: vec!["done[7]".to_string()] }];
    assert_eq!(found(one, (and_date, 7), AskedChanges { marks: &[], edits: &edits }), [finding(FindingLevel::Risky, "the date", why)]);
    assert_eq!(found(one, (and_date, 1), marked), [], "its own count fits, so it is the script the package knows");
}

#[test]
fn a_reason_to_stop_a_change_is_asked_for()
{
    let bare = PROGRESS.replace("early = \"its phone call never comes then\"", "early = { level = \"stops\" }");
    let refused = crate::progress::parse_progress(&bare).expect_err("a stop without a reason").to_string();
    assert!(refused.contains("needs a `reason` in `early`"), "{refused}");
}
