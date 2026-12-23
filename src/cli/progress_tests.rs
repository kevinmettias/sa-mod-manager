use crate::capabilities::parse_save_layout;
use crate::capabilities::progress::{ManualMarks, evaluate_progress, parse_progress};
use crate::prelude::*;

fn repo_path(parts: &[&str]) -> PathBuf
{
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for part in parts
    {
        path = path.join(part);
    }
    return path;
}

fn gta_progress_report() -> crate::capabilities::progress::ProgressReport
{
    let layout_text = fs::read_to_string(repo_path(&[
        "packages",
        "gta-sa",
        "save-layout.toml",
    ]))
    .expect("read the save layout");
    let progress_text = fs::read_to_string(repo_path(&[
        "packages",
        "gta-sa",
        "progress.toml",
    ]))
    .expect("read the progress layout");
    let bytes = fs::read(repo_path(&[
        "packages",
        "gta-sa",
        "fixtures",
        "progress_fixture.b",
    ]))
    .expect("read the fixture save");
    let layout = parse_save_layout(&layout_text).expect("parse the save layout");
    let progress = parse_progress(&progress_text).expect("parse the progress layout");
    let size = u64::try_from(bytes.len()).expect("fixture size fits u64");
    let save_format = layout
        .match_file("progress_fixture.b", size)
        .expect("the layout matches the fixture");
    let annotated = save_format.interpret(&bytes).expect("interpret the fixture");
    assert!(
        annotated
            .checksum
            .as_ref()
            .is_some_and(|checksum| checksum.verified),
        "the fixture checksum verifies"
    );
    return evaluate_progress(&progress, &annotated, &ManualMarks::default());
}

#[test]
fn gta_progress_fixture_reports_literal_counts()
{
    let report = gta_progress_report();
    assert_eq!(report.categories.len(), 5);
    let category = |id: &str| {
        return report
            .categories
            .iter()
            .find(|category| category.id == id)
            .expect("category exists");
    };

    let tags = category("tags");
    assert_eq!(tags.name, "Gang tags");
    assert_eq!(tags.done, 3);
    assert_eq!(tags.missing, 97);
    assert_eq!(tags.unknown, 0);
    assert_eq!(tags.total, 100);
    assert_eq!(format!("{:.2}", tags.percent), "3.00");
    assert_eq!(
        tags.missing_items.first().map(|item| item.id.as_str()),
        Some("tag-003")
    );

    let snapshots = category("snapshots");
    assert_eq!(snapshots.done, 12);
    assert_eq!(snapshots.missing, 0);
    assert_eq!(snapshots.unknown, 50);
    assert_eq!(snapshots.total, 50);
    assert_eq!(snapshots.count, Some(12));
    assert_eq!(
        snapshots.unknown_reason.as_deref(),
        Some("the save stores only a count")
    );
    assert_eq!(format!("{:.2}", snapshots.percent), "24.00");
    assert!(snapshots.missing_items.is_empty());
    assert_eq!(snapshots.unknown_items.len(), 50);
    assert!(
        snapshots.item_states.iter().all(Option::is_none),
        "count-only items stay unknown so map markers are neutral"
    );

    let horseshoes = category("horseshoes");
    assert_eq!(horseshoes.done, 7);
    assert_eq!(horseshoes.missing, 0);
    assert_eq!(horseshoes.unknown, 50);
    assert_eq!(horseshoes.total, 50);
    assert_eq!(format!("{:.2}", horseshoes.percent), "14.00");

    let oysters = category("oysters");
    assert_eq!(oysters.done, 0);
    assert_eq!(oysters.missing, 0);
    assert_eq!(oysters.unknown, 50);
    assert_eq!(oysters.total, 50);
    assert_eq!(format!("{:.2}", oysters.percent), "0.00");

    let jumps = category("unique_stunt_jumps");
    assert_eq!(jumps.done, 2);
    assert_eq!(jumps.missing, 68);
    assert_eq!(jumps.unknown, 0);
    assert_eq!(jumps.total, 70);
    assert_eq!(format!("{:.2}", jumps.percent), "2.86");

    assert_eq!(format!("{:.2}", report.true_percent_by_item), "7.50");
    assert_eq!(format!("{:.2}", report.true_percent_by_category), "8.77");
    assert!(
        report.game_percent.is_some(),
        "the game's own completion figure is read from stats.float[0]"
    );
}
