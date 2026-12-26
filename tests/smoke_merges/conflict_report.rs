//! `conflicts --diff` says whether each merge is deployed, or why not.

use super::fixture::{ADDED, MergeAnswer, MergeFixture, SHARED};

fn merge_of<'report>(report: &'report serde_json::Value, target: &str) -> &'report serde_json::Value
{
    return report
        .pointer("/semantic_merges")
        .and_then(serde_json::Value::as_array)
        .and_then(|merges| {
            return merges
                .iter()
                .find(|merge| return merge.pointer("/target").and_then(serde_json::Value::as_str) == Some(target));
        })
        .unwrap_or_else(|| panic!("the report covers {target}: {report}"));
}

fn text<'value>(value: &'value serde_json::Value, field: &str) -> &'value str
{
    return value
        .pointer(field)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("{field} is text: {value}"));
}

#[test]
fn the_report_says_which_merges_are_deployed_and_why_others_are_not()
{
    let fixture = MergeFixture::new("merge-report", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.write_profile(serde_json::json!({ "winners": { SHARED: "first" } }));

    let report = fixture.json(&["conflicts", "default", "--diff", "--json"]);

    let added = merge_of(&report, ADDED);
    assert_eq!(text(added, "/state"), "deployed");
    let shared = merge_of(&report, SHARED);
    assert_eq!(text(shared, "/state"), "not-merged");
    assert_eq!(text(shared, "/winner"), "first");
    assert!(text(shared, "/reason").contains("winner"), "the stored rule is the reason: {shared}");

    let output = fixture.succeed(&["conflicts", "default", "--diff"]);
    let human = String::from_utf8_lossy(&output.stdout);
    assert!(human.contains(ADDED) && human.contains("merge-game.joiner"), "{human}");
    let merged_hex = text(added, "/merged_hex");
    assert!(!human.contains(merged_hex), "the merged bytes stay out of the text output: {human}");
    fixture.remove();
}

#[test]
fn the_report_says_a_refused_merge_blocks_the_deployment()
{
    let fixture = MergeFixture::new(
        "merge-report-refused",
        &[("merge-game.broken", MergeAnswer::Fixed(r#"{"merged":true}"#))],
    );

    let report = fixture.json(&["conflicts", "default", "--diff", "--json"]);

    let shared = merge_of(&report, SHARED);
    assert_eq!(text(shared, "/state"), "refused");
    assert!(text(shared, "/reason").contains("merge-game.broken"), "{shared}");
    fixture.remove();
}
