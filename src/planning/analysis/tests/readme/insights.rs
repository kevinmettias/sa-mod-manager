//! Tests for readme insights: payload choice tables and recognized layouts.

use crate::prelude::FixtureValue;
use super::super::super::layout_file_name_matches;
use super::*;

#[test]
fn streaming_nodes_files_are_recognized()
{
    let matches = |path: &str| {
        return layout_file_name_matches(path, Some("nodes"), Some(".dat"), true);
    };
    assert!(matches("modloader/x/nodes0.dat"));
    assert!(matches("NODES63.DAT"));
    assert!(!matches("nodes.dat"));
    assert!(!matches("handling.cfg"));
}

#[test]
fn readme_tables_describing_payload_choices_become_insights()
{
    let root = test_root("readme_choice");
    fs::write(root.join("GTA5.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("choice.zip");
    write_zip_package(
        &package,
        &[
            ("RSE5.3_StandardFull.oiv", "archive"),
            ("RSE5.3_OnlySound_NoMeta.oiv", "archive"),
            (
                "Readme.txt",
                "RSE5.3_StandardFull.oiv => Full Mod\n\
                     RSE5.3_OnlySound_NoMeta.oiv => Only Sound Version (no meta files edit)\n",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let insight = report
        .readme_insights
        .iter()
        .find(|insight| insight.rule_id == "readme.choice-table")
        .fixture("the described choice is an insight");
    assert!(insight.detail.contains("StandardFull"));
    assert!(insight.detail.contains("OnlySound"));
    assert_eq!(insight.source_readme, "Readme.txt");

    // Two described files without choice wording are a table, not a choice.
    let plain = root.join("plain.zip");
    write_zip_package(
        &plain,
        &[
            ("a.dat", "x"),
            ("b.dat", "y"),
            ("Readme.txt", "a.dat => first data file\nb.dat => second data file\n"),
        ],
    );
    let report = analyze_package(&plain, &root)
        .fixture("the test fixture is created before this assertion reads it");
    assert!(
        !report
            .readme_insights
            .iter()
            .any(|insight| insight.rule_id == "readme.choice-table")
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn package_layout_rules_produce_layout_insights()
{
    let root = test_root("readme_layout_package");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("layout.zip");
    write_zip_package(
        &package,
        &[
            ("Pack/readme.txt", "Copy the files into the game folder.\n"),
            ("Pack/data/handling.cfg", "x"),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    assert!(
        report
            .readme_insights
            .iter()
            .any(|insight| insight.rule_id == "layout.template" && insight.detail.contains("root mirror")),
        "package-declared layout rules produce layout insights"
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}
