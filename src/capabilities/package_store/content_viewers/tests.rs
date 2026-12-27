//! Tests for the viewers and capabilities a package declares in
//! `categories.toml`, read through package loading.

use crate::capabilities::package_store::{
    ContentCategoryRule, PACKAGE_CONTRACT, PackageOutcome, PackageRoots, load_packages,
};
use crate::model::{
    CompanionFiles, ContentViewer, RuntimeCapability, ViewerBadge, ViewerColumn, ViewerColumnKind,
    ViewerGrouping,
};
use crate::prelude::{FixtureValue, fs};
use crate::test_support::{remove_fixture_tree, test_fixture_root};

const PACKAGE: &str = "hook-categories";

/// Load a package whose `categories.toml` is `text`: its category rules, or
/// why it was refused.
fn load(name: &str, text: &str) -> Result<Vec<ContentCategoryRule>, String>
{
    let root = test_fixture_root(&format!("content_viewers_{name}"));
    let directory = root.join(PACKAGE);
    fs::create_dir_all(&directory).fixture("create the package");
    fs::write(
        directory.join("package.toml"),
        format!(
            "id = \"{PACKAGE}\"\nversion = \"1.0.0\"\ncontract = \"{PACKAGE_CONTRACT}\"\nadapter = \"{PACKAGE}\"\ncapabilities = [\"content-categories\"]\n"
        ),
    )
    .fixture("write the manifest");
    fs::write(directory.join("categories.toml"), text).fixture("write the categories");
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: root.join("installed"),
        bundled: root.clone(),
    };
    let set = load_packages(&roots).fixture("load the packages");
    let outcome = set
        .records()
        .iter()
        .find(|record| return record.id == PACKAGE)
        .map(|record| return record.outcome.clone())
        .fixture("the package is listed");
    remove_fixture_tree(&root);
    return match outcome
    {
        PackageOutcome::Loaded(package) =>
        {
            Ok(package.content_categories.map(|spec| return spec.rules).unwrap_or_default())
        }
        PackageOutcome::Rejected { reason } => Err(reason),
        other => panic!("the package was neither loaded nor refused: {other:?}"),
    };
}

/// A category that uses the viewer `id`, after the text of `viewers`.
fn category_using(id: &str, viewers: &str) -> String
{
    return format!("{viewers}\n[[category]]\nid = \"hooks\"\nlabel = \"Hooks\"\nviewer = \"{id}\"\nmatch_extensions = [\"hook\"]\n");
}

#[test]
fn a_package_describes_its_own_viewer()
{
    let text = category_using(
        "hook-table",
        r#"
[[viewer]]
id = "hook-table"
group_by = "folder"
badges = ["conflicts"]

[[viewer.section]]
title = "hooks"
note = "Loaded in name order."
match_extensions = ["HOOK"]
companion_extensions = ["ini"]
columns = [{ show = "target", label = "Hook" }, "winner", "companions"]

[[viewer.section]]
title = "everything else"
"#,
    );

    let rules = load("described", &text).expect("the package loads");

    let viewer = &rules.first().expect("the category").viewer;
    assert_eq!(viewer.id, "hook-table");
    assert_eq!(viewer.group_by, ViewerGrouping::Folder);
    assert_eq!(viewer.badges, vec![ViewerBadge::Conflicts]);
    let [hooks, rest] = viewer.sections.as_slice() else {
        panic!("two sections: {:?}", viewer.sections);
    };
    assert_eq!(hooks.match_extensions, vec!["hook".to_string()]);
    assert_eq!(hooks.companions, CompanionFiles::WithExtension(vec!["ini".to_string()]));
    let headings: Vec<(ViewerColumnKind, &str)> =
        hooks.columns.iter().map(|column| return (column.kind, column.label.as_str())).collect();
    assert_eq!(
        headings,
        vec![
            (ViewerColumnKind::Target, "Hook"),
            (ViewerColumnKind::Winner, "Winner"),
            (ViewerColumnKind::Companions, "Companions"),
        ]
    );
    assert!(rest.is_remainder());
    assert_eq!(rest.columns, ViewerColumn::defaults());
}

#[test]
fn a_category_without_a_viewer_gets_the_grouped_one()
{
    let rules = load("default", "[[category]]\nid = \"hooks\"\nlabel = \"Hooks\"\nmatch_extensions = [\"hook\"]\n").expect("the package loads");
    assert_eq!(rules.first().expect("the category").viewer, ContentViewer::grouped());

    let named = load("default_named", &category_using("grouped", "")).expect("the package loads");
    assert_eq!(named.first().expect("the category").viewer, ContentViewer::grouped());
}

#[test]
fn an_unknown_viewer_is_a_package_error_that_names_the_known_ones()
{
    let described = "[[viewer]]\nid = \"hook-table\"\n";
    let reason = load("unknown", &category_using("hook-tabel", described)).expect_err("the package is refused");
    assert!(reason.contains("category `hooks` uses viewer `hook-tabel`"), "{reason}");
    assert!(reason.contains("hook-table, grouped"), "{reason}");
}

#[test]
fn a_viewer_the_host_cannot_show_is_refused()
{
    for (name, viewer, expected) in [
        ("typo", "colums = [\"target\"]", "field `colums` is not known"),
        ("grouping", "group_by = \"colour\"", "`group_by` value `colour` is not supported"),
        ("badge", "group_by = \"winner\"\nbadges = [\"stars\"]", "badge `stars` is not supported"),
        ("loose_badge", "badges = [\"conflicts\"]", "name a `group_by`"),
        (
            "priority_badge",
            "group_by = \"runtime-folder\"\nbadges = [\"priority\"]",
            "needs a `priority_source`",
        ),
        (
            "priority_source",
            "group_by = \"winner\"\npriority_source = \"folder-priorities\"",
            "`priority_source` orders the groups",
        ),
        (
            "wrong_source",
            "group_by = \"runtime-folder\"\npriority_source = \"script-inventory\"",
            "use folder-priorities",
        ),
        ("untitled", "[[viewer.section]]\nmatch_extensions = [\"hook\"]", "a section needs a `title`"),
        (
            "early_remainder",
            "[[viewer.section]]\ntitle = \"rest\"\n[[viewer.section]]\ntitle = \"hooks\"\nmatch_extensions = [\"hook\"]",
            "section `rest` has no match rule",
        ),
        (
            "hidden_companions",
            "[[viewer.section]]\ntitle = \"hooks\"\nmatch_extensions = [\"hook\"]\ncompanion_extensions = [\"*\"]",
            "belong together",
        ),
        (
            "column",
            "[[viewer.section]]\ntitle = \"hooks\"\ncolumns = [\"size\"]",
            "`columns` value `size` is not supported",
        ),
        (
            "column_twice",
            "[[viewer.section]]\ntitle = \"hooks\"\ncolumns = [\"target\", \"target\"]",
            "column `target` is listed twice",
        ),
    ]
    {
        let text = category_using("hook-table", &format!("[[viewer]]\nid = \"hook-table\"\n{viewer}\n"));
        let reason = load(name, &text).expect_err("the package is refused");
        assert!(reason.contains("viewer `hook-table`"), "{name} names the viewer: {reason}");
        assert!(reason.contains(expected), "{name}: {reason}");
    }
}

#[test]
fn a_viewer_is_described_once_and_not_under_the_hosts_id()
{
    let twice = "[[viewer]]\nid = \"hook-table\"\n[[viewer]]\nid = \"hook-table\"\n";
    let reason = load("twice", &category_using("hook-table", twice)).expect_err("the package is refused");
    assert!(reason.contains("viewer `hook-table` is declared twice"), "{reason}");

    let own = load("host_id", &category_using("grouped", "[[viewer]]\nid = \"grouped\"\n"))
        .expect_err("the package is refused");
    assert!(own.contains("viewer `grouped` is the host's own"), "{own}");
}

#[test]
fn a_category_names_the_runtime_mechanisms_it_takes_part_in()
{
    let text = "[[category]]\nid = \"hooks\"\nlabel = \"Hooks\"\nmatch_extensions = [\"hook\"]\ncapabilities = [\"script-inventory\"]\n";
    let rules = load("capability", text).expect("the package loads");
    assert_eq!(
        rules.first().expect("the category").capabilities,
        vec![RuntimeCapability::ScriptInventory]
    );

    let unknown = "[[category]]\nid = \"hooks\"\nlabel = \"Hooks\"\ncapabilities = [\"hook-inventory\"]\n";
    let reason = load("capability_unknown", unknown).expect_err("the package is refused");
    assert!(reason.contains("category `hooks` capability `hook-inventory` is not supported"), "{reason}");
    assert!(reason.contains("folder-priorities or script-inventory"), "{reason}");
}
