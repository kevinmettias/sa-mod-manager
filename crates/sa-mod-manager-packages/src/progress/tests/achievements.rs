//! Achievements: how far a save is with each, and which data is refused.

use super::*;
use crate::package_store::platform_packages;
use crate::progress::achievements::{AchievementStanding, LeftForAchievement, parse_achievements};
use crate::progress::item_patterns::matches_pattern;

const ACHIEVEMENTS: &str = r#"
[[achievement]]
id = "ALL_JUMPS"
items = ["jumps/*"]

[[achievement]]
id = "ONE_JUMP"
items = ["jumps/jump-01"]

[[achievement]]
id = "FOUR_SNAPSHOTS"
items = [{ of = "snapshots/*", needed = 4 }]

[[achievement]]
id = "SOME_OF_BOTH"
items = ["snapshots/snapshot-00", { of = ["jumps/*", "tags/*"], needed = 3 }]
what = "jumps and tags"
also = "a dance"

[[achievement]]
id = "HALF_THE_GAME"
game_percent = 50
what = "percent of the game"

[[achievement]]
id = "THIRTEEN"
fields = [{ of = ["counters.*", "progress.percent_complete"], sum = 13 }]
what = "points"

[[achievement]]
id = "EACH_FIVE"
fields = [{ of = "counters.*", each = 5 }, { of = "progress.percent_complete", each = 5 }]
what = "figures at 5"

[[achievement]]
id = "WRITTEN_OUT"
fields = [{ of = ["counters.marbles", "counters.snapshots"], each = 5 }]
what = "figures at 5"

[[achievement]]
id = "NOT_TOO_MANY"
fields = [{ of = "counters.snapshots", at_most = 3 }, { of = "progress.percent_complete", at_most = 9 }]
what = "conditions"

[[achievement]]
id = "ANOTHER_STORY"
fields = [{ of = "episode.*", each = 5 }]
what = "figures at 5"

[[untied]]
ids = ["DANCE", "SONG"]
why = "the save has no music"
"#;

fn standings() -> Vec<AchievementStanding>
{
    let progress = parse_progress(PROGRESS).expect("progress layout parses");
    let annotated = annotated_save();
    let report = evaluate_progress(&progress, &annotated, &ManualMarks::default());
    return parse_achievements(ACHIEVEMENTS, &progress).expect("the achievements parse").in_save(&progress, &annotated, &report);
}

#[test]
fn a_save_says_how_far_it_is_with_each_achievement()
{
    let told: Vec<(String, u64, u64, u64, String)> =
        standings().into_iter().map(|one| return (one.id, one.done, one.needed, one.unknown, one.what)).collect();
    let expected = [
        ("ALL_JUMPS", 1, 2, 0, "jumps"),
        ("ONE_JUMP", 0, 1, 0, "jumps"),
        ("FOUR_SNAPSHOTS", 3, 4, 0, "snapshots"),
        // One jump, one tag, and two tags the save has no word on; and which
        // snapshots were taken is not known, only how many.
        ("SOME_OF_BOTH", 2, 4, 2, "jumps and tags"),
        ("HALF_THE_GAME", 10, 50, 0, "percent of the game"),
        ("THIRTEEN", 13, 13, 0, "points"),
        ("EACH_FIVE", 1, 2, 0, "figures at 5"),
        ("WRITTEN_OUT", 0, 1, 0, "figures at 5"),
        ("NOT_TOO_MANY", 1, 2, 0, "conditions"),
    ]
    .map(|(id, done, needed, unknown, what)| return (id.to_string(), done, needed, unknown, what.to_string()));
    assert_eq!(told, expected, "the achievement of a story that the save does not have is left out");
}

#[test]
fn what_is_left_is_named_where_the_save_says_it()
{
    let left = |id: &str| {
        let standing = standings().into_iter().find(|one| return one.id == id).expect("the save tells of it");
        return standing.left.into_iter().map(|left| return left.key).collect::<Vec<_>>();
    };
    assert_eq!(left("ALL_JUMPS"), ["jumps/jump-01"]);
    assert!(left("FOUR_SNAPSHOTS").is_empty(), "the save keeps a mere count");
    assert_eq!(left("EACH_FIVE"), ["counters.snapshots"]);
    for id in ["EACH_FIVE", "WRITTEN_OUT"]
    {
        let named = standings().into_iter().find(|one| return one.id == id).expect("the save tells of it").left;
        assert_eq!(named.first().map(|left| return left.name.as_str()), Some("Snapshots"), "{id}");
        assert_eq!(named.first().map(LeftForAchievement::in_words).as_deref(), Some("Snapshots (3 of 5)"), "{id}");
    }
    let over = standings().into_iter().find(|one| return one.id == "NOT_TOO_MANY").expect("the save tells of it").left;
    let words: Vec<String> = over.iter().map(LeftForAchievement::in_words).collect();
    assert_eq!(words, ["progress.percent_complete (10, and it may be 9 at most)"], "nothing can be done to get there");
    let both = standings().into_iter().find(|one| return one.id == "SOME_OF_BOTH").expect("the save tells of it");
    assert_eq!(both.also.as_deref(), Some("a dance"));
    assert!(!both.is_met());
}

#[test]
fn an_achievement_that_no_save_can_tell_says_why()
{
    let progress = parse_progress(PROGRESS).expect("progress layout parses");
    let ties = parse_achievements(ACHIEVEMENTS, &progress).expect("the achievements parse");
    assert_eq!(ties.reason_untied("SONG"), Some("the save has no music"));
    assert_eq!(ties.reason_untied("ALL_JUMPS"), None);
    assert_eq!((ties.ids().count(), ties.tied_ids().count()), (12, 10));
}

#[test]
fn what_the_bundled_packages_ask_of_a_save_is_in_its_layout()
{
    let packages = platform_packages().expect("the bundled packages");
    let mut checked = 0usize;
    for record in packages.records()
    {
        let read = |name: &str| return std::fs::read_to_string(record.directory.join(name));
        let Ok(achievements) = read("achievements.toml") else
        {
            continue;
        };
        let checklist = read("progress.toml").expect("achievements come with a checklist");
        let progress = parse_progress(&checklist).expect("the checklist parses");
        let ties = parse_achievements(&achievements, &progress).unwrap_or_else(|err| panic!("{}: {err}", record.id));
        let layout = read("save-layout.toml").expect("a checklist comes with a layout");
        let paths = paths_of(&layout.parse().expect("the layout is TOML"));
        for pattern in ties.names_of_values()
        {
            assert!(paths.iter().any(|path| return matches_pattern(pattern, path)), "{}: no save has `{pattern}`", record.id);
        }
        checked = checked.saturating_add(1);
    }
    assert!(checked > 0, "no package says anything about achievements");
}

/// The paths a layout gives to what it reads, where the first element of an
/// array stands for them all.
fn paths_of(layout: &toml::Value) -> Vec<String>
{
    let of_table = |table: &toml::value::Table| -> Vec<String> {
        let own = table.get("path").and_then(toml::Value::as_str);
        if let Some((own, element)) = own.zip(table.get("element"))
        {
            let record = element.get("fields").map(paths_of).unwrap_or_default();
            if record.is_empty()
            {
                return vec![format!("{own}[0]")];
            }
            return record.into_iter().map(|field| return format!("{own}[0].{field}")).collect();
        }
        let below = table.values().flat_map(paths_of);
        return own.map(str::to_string).into_iter().chain(below).collect();
    };
    return match layout
    {
        toml::Value::Table(table) => of_table(table),
        toml::Value::Array(entries) => entries.iter().flat_map(paths_of).collect(),
        _ => Vec::new(),
    };
}

#[test]
fn data_that_cannot_be_meant_is_refused()
{
    let progress = parse_progress(PROGRESS).expect("progress layout parses");
    for (text, reason) in [
        ("", "neither"),
        ("[[achievement]]\nid = \"A\"\n", "needs `items`"),
        ("[[achievement]]\nid = \"\"\nitems = [\"jumps/*\"]\n", "needs an `id`"),
        ("[[achievement]]\nid = \"A\"\nitems = [\"leaps/*\"]\n", "`leaps/*`"),
        ("[[achievement]]\nid = \"A\"\nitems = [{ of = [\"jumps/*\", \"leaps/*\"], needed = 1 }]\n", "`leaps/*`"),
        ("[[achievement]]\nid = \"A\"\nitems = [{ of = \"jumps/*\", needed = 3 }]\n", "from 1 to 2"),
        ("[[achievement]]\nid = \"A\"\nitems = [\"jumps/*\", \"tags/*\"]\n", "needs `what`"),
        ("[[achievement]]\nid = \"A\"\ngame_percent = 100\n", "needs `what`"),
        ("[[achievement]]\nid = \"A\"\ngame_percent = 101\nwhat = \"percent\"\n", "from 1 to 100"),
        ("[[achievement]]\nid = \"A\"\nfields = [{ of = \"a\", each = 1, sum = 2 }]\nwhat = \"a\"\n", "one of `each`"),
        ("[[achievement]]\nid = \"A\"\nfields = [{ of = \"a\", each = 1, at_most = 2 }]\nwhat = \"a\"\n", "one of `each`"),
        ("[[achievement]]\nid = \"A\"\nitems = [\"jumps/*\"]\n[[untied]]\nids = [\"A\"]\nwhy = \"no\"\n", "twice"),
        ("[[untied]]\nids = [\"A\"]\nwhy = \" \"\n", "`why`"),
    ]
    {
        let refused = parse_achievements(text, &progress).expect_err("it is refused").to_string();
        assert!(refused.contains(reason), "`{text}` gives `{refused}`");
    }
}

#[test]
fn an_edition_has_the_achievements_of_the_package_that_keeps_its_checklist()
{
    let tied_ids = |package: &str| -> Option<Vec<String>> {
        let ties = load_achievement_ties(package, Path::new("no-such-game")).expect("the shipped packages are read")?;
        return Some(ties.tied_ids().map(str::to_string).collect());
    };
    let packages = platform_packages().expect("the bundled packages");
    let has_own = |id: &str| return packages.records().iter().any(|record| return record.id == id && record.directory.join("achievements.toml").is_file());
    let mut editions = 0usize;
    for record in packages.records().iter().filter(|record| return !has_own(&record.id))
    {
        let keeper = record.dependency_ids().into_iter().find(|id| return has_own(id));
        assert_eq!(tied_ids(&record.id), keeper.as_deref().and_then(tied_ids), "{}", record.id);
        editions = editions.saturating_add(usize::from(keeper.is_some()));
    }
    assert!(editions > 1, "{editions} editions share the package that keeps their checklist");
}
