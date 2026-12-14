//! Tests for which documents are read as readmes: declared instructions, licenses, changelogs, data tables and non-ASCII text.

use super::super::super::has_readme_injectable_table;
use super::*;

#[test]
fn readme_with_table_rows_is_flagged_but_prose_is_not()
{
    // A handling.cfg-style row has many numeric fields.
    let handling_row = "INFERNUS 1000.0 5000.0 2.0 0.0 0.3 -0.1 75 0.8 0.9 27.0 200.0";
    assert!(has_readme_injectable_table(handling_row));
    // Ordinary prose (and a couple of version numbers) is not flagged.
    let prose = "Install v1.2 into your game. Requires CLEO 4.3. Enjoy!";
    assert!(!has_readme_injectable_table(prose));
    // Comment lines are ignored.
    assert!(!has_readme_injectable_table("; 1 2 3 4 5 6 7 8 9 10"));
}

#[test]
fn a_document_that_declares_installation_is_read_despite_its_name()
{
    let root = test_root("probe_readme");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("docs.zip");
    write_zip_package(
        &package,
        &[
            (
                "informations.txt",
                "Informations\n\nYou need OpenIV to install these files.\n\nInstallation instructions are inside the location named folders.\n",
            ),
            ("config.txt", "speed=1\nvolume=2\n"),
            ("payload/data.dat", "x"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    assert!(
        report.readmes.iter().any(|path| path.ends_with("informations.txt")),
        "an install-instructions document is a readme: {:?}",
        report.readmes
    );
    assert!(
        !report.readmes.iter().any(|path| path.ends_with("config.txt")),
        "a plain config is not a readme: {:?}",
        report.readmes
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

pub(in crate::planning::analysis::tests) const WINDOW_PADDING: std::ops::Range<usize> = 70..90;

pub(in crate::planning::analysis::tests) const CYRILLIC_LETTERS: usize = 45;

#[test]
fn text_outside_ascii_before_needed_does_not_stop_a_readme_being_read()
{
    // The negation check looks back a fixed number of bytes before
    // "needed". A character outside ASCII straddling that point (accented
    // text, Cyrillic, a symbol) made the slice cut through it, and reading
    // the readme panicked: the package could not be analysed or imported.
    for wide in ['\u{e9}', '\u{20ac}', '\u{1f600}']
    {
        for pad in WINDOW_PADDING
        {
            let line = format!("{wide}{}needed", "a".repeat(pad));
            assert!(!super::super::super::has_negated_requirement(&line), "{line}");
        }
    }
    // As an import reads it: a readme line in Cyrillic that needs a mod.
    let root = test_root("requirement_wide_window");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("readme.zip");
    let readme = format!("x {} needed\n", "\u{43c}".repeat(CYRILLIC_LETTERS));
    write_zip_package(&package, &[("readme.txt", readme.as_str()), ("CLEO/script.cs", "x")]);
    analyze_package(&package, &root).expect("the readme is read");
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn instruction_documents_are_ordered_before_readme_named_samples()
{
    let root = test_root("probe_readme_order");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("many.zip");
    let mut entries: Vec<(String, String)> = Vec::new();
    for index in 0..SAMPLE_LEVELS
    {
        entries.push((format!("docs/readme{index}.txt"), "hello".to_string()));
    }
    entries.push((
        "informations.txt".to_string(),
        "Installation: copy the files to the game folder.".to_string(),
    ));
    let borrowed: Vec<(&str, &str)> = entries
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    write_zip_package(&package, &borrowed);

    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    assert!(
        report
            .readmes
            .first()
            .is_some_and(|path| path.ends_with("informations.txt")),
        "the content-detected instructions lead the bounded sample: {:?}",
        report.readmes
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn readme_table_injection_becomes_a_package_risk()
{
    let root = test_root("readme_injection_risk");
    let package = root.join("carpack.zip");
    write_zip_package(
        &package,
        &[
            (
                "readme.txt",
                "Paste this handling line:\nINFERNUS 1000.0 5000.0 2.0 0.0 0.3 -0.1 75 0.8 0.9 27.0 200.0 10.0",
            ),
            ("infernus.dff", "model"),
        ],
    );

    let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
    assert!(
        report
            .risks
            .iter()
            .any(|r| r.contains("std.data scans .txt")),
        "risks: {:?}",
        report.risks
    );
    remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn change_log_names_are_recognized()
{
    assert!(super::super::super::is_change_log_document("modloader/.data/CHANGELOG.md"));
    assert!(super::super::super::is_change_log_document("Release_Notes.txt"));
    assert!(super::super::super::is_change_log_document("whats-new.md"));
    assert!(!super::super::super::is_change_log_document("Readme.txt"));
    assert!(!super::super::super::is_change_log_document("Leia-me.txt"));
}
