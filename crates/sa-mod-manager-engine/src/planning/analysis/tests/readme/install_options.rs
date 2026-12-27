//! Tests for install options a readme names in prose.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn readme_choices_that_contain_main_payload_are_not_options()
{
    let candidates = vec![
        "main files/patch 7/tbogt/common".to_string(),
        "main files/patch 7/tlad/pc".to_string(),
    ];
    assert!(super::super::super::is_candidate_ancestor("Main Files/Patch 7", &candidates));
    assert!(!super::super::super::is_candidate_ancestor("Optionals/Visual", &candidates));
    assert!(!super::super::super::is_candidate_ancestor(
        "Main Files/Patch 7/TBoGT/common",
        &candidates
    ));
}

#[test]
fn prose_alternatives_beside_options_become_an_option_family()
{
    let root = test_root("prose_options");
    fs::write(root.join("SaintsRowTheThird.exe"), b"exe")
        .expect("the test fixture is created before this assertion reads it");
    let package = root.join("prose-options.zip");
    write_zip_package(
        &package,
        &[
            (
                "SR3_Female_Nude_V.2/Readme.txt",
                "Navigate pubic hair options (Waxed or with Pubic hair) and move files into install folder aswell",
            ),
            ("SR3_Female_Nude_V.2/Pubic Hair/customize_player.asm_pc", "pubic"),
            ("SR3_Female_Nude_V.2/Waxed/customize_player.asm_pc", "waxed"),
            ("SR3_Female_Nude_V.2/Female Asian.str2_pc", "base"),
        ],
    );
    let report = analyze_package(&package, &root)
        .expect("the test fixture is created before this assertion reads it");
    assert!(
        report
            .option_groups
            .iter()
            .any(|group| group.ends_with("Pubic Hair")),
        "the prose names Pubic Hair as a choice: {:?}",
        report.option_groups
    );
    assert!(
        report.option_groups.iter().any(|group| group.ends_with("Waxed")),
        "the prose names Waxed as a choice: {:?}",
        report.option_groups
    );
    fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn readme_prose_install_options_become_option_folders()
{
    let root = test_root("readme_install_options");
    fs::write(root.join("GTA5.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("lights.zip");
    write_zip_package(
        &package,
        &[
            (
                "README.txt",
                "File contains two main different install options, HPS (4139 lights) and LED (4421 lights).\n",
            ),
            ("Set/HPS Lights/a.dat", "hps"),
            ("Set/LED Lights/b.dat", "led"),
            ("Other/Alpha/x.dat", "alpha"),
            ("Other/Beta/y.dat", "beta"),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    assert!(report.option_groups.iter().any(|option| option == "Set/HPS Lights"));
    assert!(report.option_groups.iter().any(|option| option == "Set/LED Lights"));
    assert!(!report.option_groups.iter().any(|option| option == "Other/Alpha"));
    assert!(!report.option_groups.iter().any(|option| option == "Other/Beta"));
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}
