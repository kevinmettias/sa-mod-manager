//! Tests for the package folder or file a readme line is read to name as its source.

use super::*;

#[test]
fn a_variant_readme_does_not_borrow_its_sibling_options_files()
{
    let root = test_root("option_borrow");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("variants.zip");
    write_zip_package(
        &package,
        &[
            (
                "Mod/ReadMe.txt",
                "There are two install options: Add-on or Replace.
",
            ),
            ("Mod/Add-on/x64/file.dat", "addon"),
            ("Mod/Add-on/ReadMe.txt", "Extract the x64 folder to the game root.
"),
            ("Mod/Replace/file.dat", "replace"),
            ("Mod/Replace/ReadMe.txt", "To install the car go to x64
"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    assert!(
        report
            .option_groups
            .iter()
            .any(|group| group.ends_with("Add-on"))
            && report
                .option_groups
                .iter()
                .any(|group| group.ends_with("Replace")),
        "both variants are options: {:?}",
        report.option_groups
    );
    let replace_sources: Vec<&str> = report
        .readme_instructions
        .iter()
        .filter(|instruction| {
            instruction.source_readme.ends_with("Replace/ReadMe.txt")
                && matches!(instruction.action, ReadmeAction::Copy)
        })
        .filter_map(|instruction| instruction.source.as_deref())
        .collect();
    assert!(
        replace_sources.iter().all(|source| !source.contains("Add-on")),
        "a Replace readme must not claim the Add-on variant: {replace_sources:?}"
    );
    let addon_sources: Vec<&str> = report
        .readme_instructions
        .iter()
        .filter(|instruction| {
            instruction.source_readme.ends_with("Add-on/ReadMe.txt")
                && matches!(instruction.action, ReadmeAction::Copy)
        })
        .filter_map(|instruction| instruction.source.as_deref())
        .collect();
    assert!(
        addon_sources.iter().any(|source| source.contains("Add-on")),
        "an Add-on readme keeps its own folder: {addon_sources:?}"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_named_download_file_does_not_borrow_a_package_folder()
{
    let root = test_root("named_download_file");
    fs::write(root.join("GTAIV.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("enb.zip");
    write_zip_package(
        &package,
        &[
            (
                "ENB Files (READ or nothing will work!).txt",
                "You'll need to download ENB's \"d3d9.dll\" file.\n\nInstallation:\n\n1. Open up the \"Wrapper version\" folder from the downloaded .zip file\n\n2. ONLY move \"d3d9.dll\" from the Wrapper version folder to your GTA IV main folder\n",
            ),
            ("Optionals/readme.ini", "x"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let move_instruction = report
        .readme_instructions
        .iter()
        .find(|instruction| instruction.text.contains("ONLY move"))
        .expect("the move line is read as an instruction");
    assert_eq!(move_instruction.action, ReadmeAction::Copy);
    assert_eq!(
        move_instruction.source, None,
        "a file named from a download must not borrow an unrelated package folder"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn readme_infers_missing_cleo_source_from_package_contents()
{
    let root = test_root("readme_infer_cleo_source");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("cleo-source.zip");
    write_zip_package(
        &package,
        &[
            ("README.txt", "Copy the files into the CLEO folder."),
            ("scripts/gravityfix.cs", "script"),
            ("scripts/gravityfix.fxt", "text"),
        ],
    );

    let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);

    let [instruction] = report.readme_instructions.as_slice() else {
        panic!("expected one readme instruction, got {}", report.readme_instructions.len());
    };
    assert_eq!(instruction.source.as_deref(), Some("scripts"));
    assert_eq!(instruction.target.as_deref(), Some("CLEO"));
    assert!(instruction.confidence >= REVIEW_CONFIDENCE_ASSERTION);
    assert!(
        instruction
            .confidence_reasons
            .iter()
            .any(|reason| reason.contains("package contents"))
    );
    // The instruction names "scripts" as a whole, but the package mixes a
    // CLEO script with CLEO text. Each file keeps its own destination
    // instead of both being copied into one folder.
    assert_eq!(plan.operations.len(), SAMPLE_TWO);
    let script = plan
        .operations
        .iter()
        .find(|operation| operation.source_root.ends_with("gravityfix.cs"))
        .expect("the CLEO script gets its own operation");
    assert_eq!(script.target_root, root.join("CLEO"));
    let text = plan
        .operations
        .iter()
        .find(|operation| operation.source_root.ends_with("gravityfix.fxt"))
        .expect("the CLEO text gets its own operation");
    assert_eq!(text.target_root, root.join("CLEO").join("cleo_text"));
    assert!(
        script
            .notes
            .iter()
            .any(|note| note.contains("split install")),
        "the split is explained on the operation"
    );
    remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn an_authors_named_folder_root_outranks_per_file_notes()
{
    let root = test_root("readme_folder_root");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write game executable fixture");
    let package = root.join("skygfx.zip");
    write_zip_package(
        &package,
        &[
            (
                "Readme (or die).txt",
                "Extract the \"SkyGfx\" folder to the ModLoader folder.\nPlace \"skygfx.asi\" in the game folder.\n",
            ),
            ("SkyGfx/skygfx.asi", "asi"),
            ("SkyGfx/skygfx1.ini", "ini"),
            ("SkyGfx/data/colorcycle.dat", "dat"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let operations: Vec<(&str, &Path)> = plan
        .operations
        .iter()
        .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
        .collect();
    let [operation] = plan.operations.as_slice() else {
        panic!("the author's folder is one root, not one root per file: {operations:?}");
    };
    assert_eq!(operation.source_root, "SkyGfx");
    assert_eq!(
        operation.target_kind,
        crate::prelude::TargetKind::custom(
            crate::prelude::DestinationId::parse("modloader").expect("destination id")
        )
    );
    assert_eq!(
        operation.target_root.parent(),
        Some(root.join("modloader").as_path())
    );
    remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_readme_prefers_the_folder_beside_it_over_a_nested_namesake()
{
    let candidates = vec![
        "Proper Fixes".to_string(),
        "(optionals)/(optional - Avery)/Proper Fixes".to_string(),
    ];
    assert_eq!(
        super::super::super::infer_source_from_line(
            "extract the folder \"proper fixes\" to your modloader folder.",
            &candidates,
            "",
        ),
        Some("Proper Fixes".to_string()),
        "the root readme means the root folder, not an option's namesake"
    );
    assert_eq!(
        super::super::super::infer_source_from_line(
            "extract the folder \"proper fixes\" to your modloader folder.",
            &candidates,
            "(optionals)/(optional - Avery)",
        ),
        Some("(optionals)/(optional - Avery)/Proper Fixes".to_string()),
        "a readme inside the option uses the folder beside it"
    );
}

#[test]
fn an_ambiguous_namesake_is_not_guessed_as_a_source()
{
    let candidates = vec![
        "first/Proper Fixes".to_string(),
        "second/Proper Fixes".to_string(),
    ];
    assert_eq!(
        super::super::super::infer_source_from_line(
            "extract the folder \"proper fixes\" to your modloader folder.",
            &candidates,
            "",
        ),
        None,
        "two namesakes and no readme-relative match is left for review"
    );
}

/// Each readme line, its candidate folders and the chosen source.
pub(in crate::planning::analysis::tests) const SAMPLE_INFER_SOURCE_CASES: [(&str, &[&str], &str); 2] = [
    (
        "copy (optionals)/(optional - avery)/proper fixes to the modloader folder.",
        &["Proper Fixes", "(optionals)/(optional - Avery)/Proper Fixes"],
        "(optionals)/(optional - Avery)/Proper Fixes",
    ),
    (
        "1 put gta vehicle sounds to modloader folder",
        &["to modloader", "to modloader/GTA VEHICLE SOUNDS"],
        "to modloader/GTA VEHICLE SOUNDS",
    ),
];

#[test]
fn infer_source_prefers_the_path_the_line_spells_over_the_wrapper()
{
    for (line, candidates, expected) in SAMPLE_INFER_SOURCE_CASES
    {
        let owned: Vec<String> = candidates.iter().map(|entry| entry.to_string()).collect();
        assert_eq!(
            super::super::super::infer_source_from_line(line, &owned, ""),
            Some(expected.to_string()),
            "{line}"
        );
    }
}

#[test]
fn quoted_and_lossy_folder_names_match_their_candidate()
{
    assert!(super::super::super::has_line_token(super::super::super::LineNeedle {
        line: "extract the folder \"models\" to the game folder",
        needle: "models",
    }));
    assert!(super::super::super::has_line_token(super::super::super::LineNeedle {
        line: "copy the contents the \u{fffd}-main\u{fffd} in your gta san andreas",
        needle: "-main",
    }));
    assert!(super::super::super::has_line_token(super::super::super::LineNeedle {
        line: "replace (models) now",
        needle: "models",
    }));
}

#[test]
fn a_readme_quoting_a_folder_by_its_path_installs_that_folder()
{
    // "Copy the files from the \"Speedo/Extras\" folder" names a folder
    // the package holds, by its path. Only a quoted single name was
    // matched, against a folder's last component, so the path was
    // reported as a folder this package does not contain and the optional
    // folder the readme asked for was never installed.
    let root = test_root("readme_quoted_path");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("Speedo.zip");
    write_zip_package(
        &package,
        &[
            ("Speedo/CLEO/speedo.cs", "script"),
            ("Speedo/Extras/alt.cs", "alt"),
            (
                "Speedo/readme.txt",
                "Installation:\nCopy the files from the \"Speedo/Extras\" folder into the CLEO folder of your game.",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
    assert!(sources.contains(&"Speedo/Extras"), "the quoted folder installs: {sources:?}");
    assert!(
        !plan.warnings.iter().any(|warning| warning.contains("does not contain")),
        "the folder is found: {:?}",
        plan.warnings
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn the_folder_a_readme_copies_from_is_not_copied_itself()
{
    // "2. Copy the models folder from Main to your GTA folder" was read as
    // two copies, `Main/models -> models` and `Main -> Main`. The second
    // overruled the readme's other steps, and the plan copied all of Main
    // into a new Main folder in the game, where nothing loads.
    let root = test_root("copy_from_folder");
    fs::write(root.join("gta_sa.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("hd.zip");
    write_zip_package(
        &package,
        &[
            ("Main/gta_sa_hd.asi", "asi"),
            ("Main/models/hd.txd", "txd"),
            (
                "readme.txt",
                "Installation:\n1. Copy gta_sa_hd.asi to your GTA folder.\n2. Copy the models folder from Main to your GTA folder, overwrite.\n",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    let options = CommandOptions {
        game_root: root.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let plan = build_install_plan(&report, &options);
    let placements: Vec<(String, PathBuf)> = plan
        .operations
        .iter()
        .map(|operation| (operation.source_root.clone(), operation.target_root.clone()))
        .collect();
    assert!(
        placements.contains(&("Main/gta_sa_hd.asi".to_string(), root.clone())),
        "the plugin goes to the game folder: {placements:?}"
    );
    // San Andreas keeps the originals: models go to the mod's ModLoader
    // folder as `models`, not over the game's own.
    assert!(
        placements.iter().any(|(source, target)| source == "Main/models" && target.ends_with("models")),
        "the models folder stays models: {placements:?}"
    );
    assert!(
        !placements.iter().any(|(_, target)| target.starts_with(root.join("Main"))),
        "nothing lands in a Main folder: {placements:?}"
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn equally_specific_path_sources_are_ambiguous()
{
    let candidates = vec![
        "dir1/Proper Fixes".to_string(),
        "dir2/Proper Fixes".to_string(),
    ];
    assert_eq!(
        super::super::super::infer_source_from_line(
            "copy dir1/proper fixes or dir2/proper fixes to your modloader folder",
            &candidates,
            "",
        ),
        None,
        "two equally specific spelled paths are left for review"
    );
}
