use super::*;
use crate::prelude::FixtureValue;
use std::env;

fn fixture_entry(id: &str, enabled: FixtureEnabled, order: i32) -> ProfileModEntry
{
    return ProfileModEntry {
        id: id.to_string(),
        enabled: enabled.is_enabled(),
        load_order: order,
        config: PathBuf::from(format!("mods/{id}/mod.json")),
        root_overrides: BTreeMap::new(),
    };
}

#[derive(Clone, Copy)]
enum FixtureEnabled
{
    Yes,
    No,
}

impl FixtureEnabled
{
    fn is_enabled(self) -> bool
    {
        return matches!(self, FixtureEnabled::Yes);
    }
}

#[test]
fn reports_membership_enabled_and_order_changes()
{
    let root = fixture_root("changes");
    write_profile(
        &root,
        "left",
        vec![
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("shared", FixtureEnabled::Yes, 10),
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("left-only", FixtureEnabled::Yes, 20),
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("toggle", FixtureEnabled::Yes, 30),
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("first", FixtureEnabled::Yes, 40),
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("second", FixtureEnabled::Yes, 50),
        ],
    );
    write_profile(
        &root,
        "right",
        vec![
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("shared", FixtureEnabled::Yes, 15),
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("right-only", FixtureEnabled::No, 25),
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("toggle", FixtureEnabled::No, 30),
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("first", FixtureEnabled::Yes, 60),
            // literal: allow: the fixture value is the specimen under judgment
            fixture_entry("second", FixtureEnabled::Yes, 55),
        ],
    );
    let report = collect_profile_diff(&root, "left", "right").fixture("diff");
    assert_eq!(report.only_left.len(), 1);
    assert_eq!(report.only_left.first().map(|entry| entry.id.as_str()), Some("left-only"));
    assert_eq!(report.only_right.len(), 1);
    assert_eq!(report.only_right.first().map(|entry| entry.id.as_str()), Some("right-only"));
    assert_eq!(report.enabled_changes.len(), 1);
    assert_eq!(report.enabled_changes.first().map(|change| change.id.as_str()), Some("toggle"));
    let shared = report
        .load_order_changes
        .iter()
        .find(|change| change.id == "shared")
        .fixture("shared order change");
    // literal: allow: the fixture value is the specimen under judgment
    assert_eq!(shared.left, 10);
    // literal: allow: the fixture value is the specimen under judgment
    assert_eq!(shared.right, 15);
    assert_eq!(report.relative_order_changes.len(), 1);
    let relative = report.relative_order_changes.first().fixture("one relative order change");
    assert_eq!(relative.first, "first");
    assert_eq!(relative.second, "second");
    assert!(report.has_differences());
    let text = render_profile_diff(&report);
    assert!(text.contains("only in left (1)"), "{text}");
    assert!(text.contains("load order differs"), "{text}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn identical_profiles_report_no_differences()
{
    let root = fixture_root("same");
    // literal: allow: the fixture value is the specimen under judgment
    let mods = vec![fixture_entry("a", FixtureEnabled::Yes, 10), fixture_entry("b", FixtureEnabled::No, 20)];
    write_profile(&root, "left", mods.clone());
    write_profile(&root, "right", mods);
    let report = collect_profile_diff(&root, "left", "right").fixture("diff");
    assert!(!report.has_differences());
    assert!(render_profile_diff(&report).contains("identical"));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

fn fixture_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-profile-diff-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(state_directory(&root).join("profiles"))
        .fixture("create profiles directory");
    return root;
}

fn write_profile(root: &Path, name: &str, mods: Vec<ProfileModEntry>)
{
    let profile = ProfileJson {
        name: name.to_string(),
        mods,
        ..Default::default()
    };
    write_profile_json(root, &profile).fixture("write profile");
}
