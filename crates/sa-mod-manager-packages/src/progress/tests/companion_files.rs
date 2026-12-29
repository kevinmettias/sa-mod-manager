//! Categories read from a file beside the save.

use super::searched_elements::searched_save;
use crate::progress::achievements::{LeftForAchievement, parse_achievements};
use crate::progress::steps::ItemSteps;
use super::*;

const COMPANION_LAYOUT: &str = r#"
[[format]]
id = "side"
match = { name_glob = "side.dat", size = 4 }
endian = "little"

[[format.field]]
path = "levels"
at = 0
type = "u32"
"#;

const COMPANION_PROGRESS: &str = r#"
[[category]]
id = "levels"
name = "Levels"
companion = "side.dat"
item = [
    { id = "one", name = "One", state = { field = "levels", at_least = 1 } },
    { id = "two", name = "Two", state = { field = "levels", at_least = 2 }, amount = { called = "levels" } },
]

[[category]]
id = "own"
name = "In the save"
items = { count = 1, id_format = "{}" }
state = { field = "found_count" }
"#;

const COMPANION_ACHIEVEMENTS: &str = r#"
[[achievement]]
id = "TWO_LEVELS"
items = ["levels/two"]
what = "goal"

[[achievement]]
id = "BOTH"
items = ["levels/*"]
what = "ranks"
"#;

fn companion_report(beside: &companions::ReadBeside<'_>) -> ProgressReport
{
    let annotated = searched_save(&[9]);
    let progress = parse_progress(COMPANION_PROGRESS).expect("companion progress parses");
    let reader = companions::CompanionReader {
        layout: &parse_save_layout(COMPANION_LAYOUT).expect("companion layout parses"),
        codecs: &CodecSet::default(),
        install_root: Path::new("."),
        beside,
    };
    let companions = reader.read_all(&progress);
    return report::evaluate_with_companions(&progress, &annotated, &companions, &ManualMarks::default());
}

#[test]
fn progress_reads_a_category_from_a_file_beside_the_save()
{
    let report = companion_report(&|name| {
        assert_eq!(name, "side.dat");
        return Ok(Some(vec![1, 0, 0, 0]));
    });
    assert_eq!(category_named(&report, "levels").item_states, vec![Some(true), Some(false)]);
    assert_eq!(category_named(&report, "own").item_states, vec![Some(true)]);
    let told = report.steps.get("levels/two").and_then(ItemSteps::in_words);
    assert_eq!(told.as_deref(), Some("1 of 2 levels"), "how far it is comes from the same file");

    let progress = parse_progress(COMPANION_PROGRESS).expect("companion progress parses");
    let ties = parse_achievements(COMPANION_ACHIEVEMENTS, &progress).expect("the achievements parse");
    let standings: Vec<_> = ties
        .in_save(&progress, &searched_save(&[9]), &report)
        .into_iter()
        .map(|one| {
            let left = one.left.iter().map(LeftForAchievement::in_words).collect::<Vec<_>>().join(", ");
            return (one.done, one.needed, one.what, left);
        })
        .collect();
    let expected = [
        (1, 2, "levels", "Two"),
        (1, 2, "ranks", "Two (1 of 2 levels)"),
    ]
    .map(|(done, needed, what, left)| return (done, needed, what.to_string(), left.to_string()));
    assert_eq!(standings, expected, "a counted item says how far it is, alone and among others");

    let unread = |beside: &companions::ReadBeside<'_>, reason: &str| {
        let report = companion_report(beside);
        let levels = category_named(&report, "levels");
        assert_eq!((levels.done, levels.missing, levels.unknown), (0, 0, 2));
        assert_eq!(levels.unknown_reason, Some(format!("not known here, as {reason}")));
        assert_eq!(report.steps.get("levels/two").map(ItemSteps::number), None);
        assert_eq!(category_named(&report, "own").done, 1, "the save itself is still read");
    };
    unread(&|_| return Ok(None), "there is no `side.dat` beside this save");
    unread(
        &|_| return Ok(Some(vec![1, 0])),
        "the `side.dat` beside this save has an unknown format (2 bytes)",
    );
    unread(
        &|_| return Err(AppError::Usage("no access".to_string())),
        "`side.dat` cannot be read: no access",
    );
}
