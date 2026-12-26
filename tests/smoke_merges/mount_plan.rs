//! `vfs plan` mounts a merged file over the copies it was made from.

use std::path::Path;
use super::fixture::{JOINED_BYTES, MergeAnswer, MergeFixture, SHARED, read};

/// The mounted files of a plan, in the order a provider applies them.
fn mounted_files(plan: &serde_json::Value) -> Vec<(String, String)>
{
    return plan
        .pointer("/files")
        .and_then(serde_json::Value::as_array)
        .expect("a plan lists its files")
        .iter()
        .map(|file| {
            let text = |field: &str| {
                return file
                    .pointer(field)
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_else(|| panic!("{field} is text: {file}"))
                    .to_string();
            };
            return (text("/target"), text("/source"));
        })
        .collect();
}

#[test]
fn a_mount_plan_overlays_the_merged_file_last()
{
    let fixture = MergeFixture::new("merge-mounts", &[("merge-game.joiner", MergeAnswer::Joined)]);

    let plan = fixture.json(&["vfs", "plan", "default", "--json"]);

    let files = mounted_files(&plan);
    let (_, source) = files
        .iter()
        .rfind(|(target, _)| return target == SHARED)
        .unwrap_or_else(|| panic!("the shared target is mounted: {plan}"));
    let state = fixture.game.join(".sa-mod-manager");
    assert!(Path::new(source).starts_with(&state), "the merged file is the manager's own: {source}");
    assert_eq!(read(Path::new(source)), JOINED_BYTES);
    fixture.remove();
}

#[test]
fn a_refused_merge_refuses_the_mount_plan()
{
    let fixture = MergeFixture::new(
        "merge-mounts-refused",
        &[("merge-game.broken", MergeAnswer::Fixed(r#"{"merged":true,"content_hex":5}"#))],
    );

    let refused = fixture.refuse(&["vfs", "plan", "default"]);

    assert!(refused.contains("merge-game.broken"), "the refusal names the plugin: {refused}");
    fixture.remove();
}

#[test]
fn a_mount_plan_without_a_merge_writes_no_file()
{
    let fixture = MergeFixture::new(
        "merge-mounts-declined",
        &[("merge-game.decliner", MergeAnswer::Fixed(r#"{"merged":false}"#))],
    );

    fixture.json(&["vfs", "plan", "default", "--json"]);

    assert!(!fixture.game.join(".sa-mod-manager/tmp/vfs-merged").exists());
    fixture.remove();
}
