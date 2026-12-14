//! Tests for delivery choices: add-on or replace, single player or `FiveM`, and vehicle part packs.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn add_on_and_replace_choices_are_mutually_exclusive_options()
{
    let root = test_root("addon_replace_options");
    fs::write(root.join("GTA5.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("car.zip");
    write_zip_package(
        &package,
        &[
            ("[Add-On]/update/x64/dlcpacks/bc/dlc.rpf", "archive"),
            ("[Add-On]/Readme.txt", "notes"),
            ("[Replace]/osiris.yft", "model"),
            ("[Replace]/ENG Readme.txt", "notes"),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let options = &report.option_groups;
    assert!(
        options.iter().any(|group| group.contains("Add-On")),
        "options: {options:?}"
    );
    assert!(
        options.iter().any(|group| group.contains("Replace")),
        "options: {options:?}"
    );
    let archive = report
        .manual_payloads
        .iter()
        .find(|payload| payload.path.ends_with("bc/dlc.rpf"))
        .fixture("the add-on archive is a manual payload");
    assert!(archive.reason.contains("dlclist.xml"));
    // Documentation inside a choice folder is not a payload.
    assert!(
        !report
            .manual_payloads
            .iter()
            .any(|payload| payload.path.to_ascii_lowercase().ends_with("readme.txt"))
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn wrapped_add_on_and_replace_folders_are_options()
{
    let root = test_root("wrapped_addon_options");
    fs::write(root.join("GTA5.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("wrapped-car.zip");
    write_zip_package(
        &package,
        &[
            ("2017 Ford GT/ADD-ON/Files/dlc.rpf", "archive"),
            ("2017 Ford GT/REPLACE/Files/bullet.yft", "model"),
            ("2017 Ford GT/TEMPLATE/template.jpg", "image"),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let options = &report.option_groups;
    assert!(
        options.iter().any(|group| group.ends_with("ADD-ON")),
        "options: {options:?}"
    );
    assert!(
        options.iter().any(|group| group.ends_with("REPLACE")),
        "options: {options:?}"
    );
    // The image in TEMPLATE is documentation, not a payload.
    assert!(
        !report
            .manual_payloads
            .iter()
            .any(|payload| payload.path.to_ascii_lowercase().ends_with(".jpg"))
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn single_player_and_fivem_folders_are_options()
{
    let root = test_root("installation_modes");
    fs::write(root.join("GTA5.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("modes-car.zip");
    write_zip_package(
        &package,
        &[
            ("765ltv2/FiveM/765lt/stream/765lt.yft", "model"),
            ("765ltv2/SP - OIV/765lt.oiv", "archive"),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let options = &report.option_groups;
    assert!(
        options.iter().any(|group| group.ends_with("FiveM")),
        "options: {options:?}"
    );
    assert!(
        options.iter().any(|group| group.ends_with("SP - OIV")),
        "options: {options:?}"
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn replace_only_vehicle_delivery_is_explained()
{
    let root = test_root("replace_only_vehicle");
    fs::write(root.join("GTA5.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let replace_only = root.join("replace-only.zip");
    write_zip_package(
        &replace_only,
        &[("[Replace]/vehicles.meta", "<xml/>")],
    );
    let report = analyze_package(&replace_only, &root)
        .fixture("the test fixture is created before this assertion reads it");
    assert!(
        report
            .context_hints
            .iter()
            .any(|hint| hint.contains("replace-only")),
        "{:?}",
        report.context_hints
    );

    let both = root.join("both.zip");
    write_zip_package(
        &both,
        &[
            ("Car/[Replace]/vehicles.meta", "<xml/>"),
            ("Car/[Add-On]/dlc.rpf", "PK"),
        ],
    );
    let report = analyze_package(&both, &root)
        .fixture("the test fixture is created before this assertion reads it");
    assert!(
        !report
            .context_hints
            .iter()
            .any(|hint| hint.contains("replace-only")),
        "a package shipping both deliveries needs no hint: {:?}",
        report.context_hints
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn naturalvision_style_parts_and_addon_pairs_are_classified()
{
    // Real shape: NaturalVision Evolved (E:/Mods/Gta 5/Graphics): a
    // two-part installer where the parts are cumulative, and Optional
    // Add-Ons holding INSTALL/UNINSTALL .oiv pairs, with entry-level
    // choices such as trash density.
    let root = test_root("naturalvision_shape");
    fs::write(root.join("GTA5.exe"), b"exe")
        .fixture("the test fixture is created before this assertion reads it");
    let package = root.join("nve.zip");
    write_zip_package(
        &package,
        &[
            ("NV Installer - PART ONE.oiv", "PK"),
            ("NV Installer - PART TWO.oiv", "PK"),
            (
                "Optional Add-Ons/13. Darker Nights/INSTALL - Darker Nights.oiv",
                "PK",
            ),
            (
                "Optional Add-Ons/13. Darker Nights/UNINSTALL - Darker Nights.oiv",
                "PK",
            ),
            (
                "Optional Add-Ons/12. Trash Modifier/Default Trash Density/INSTALL - Default Trash Density.oiv",
                "PK",
            ),
            (
                "Optional Add-Ons/12. Trash Modifier/More Trash Density/INSTALL - More Trash Density.oiv",
                "PK",
            ),
        ],
    );
    let report = analyze_package(&package, &root)
        .fixture("the test fixture is created before this assertion reads it");
    let payload = |suffix: &str| {
        report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with(suffix))
            .fixture("payload is listed")
    };
    let part_one = payload("PART ONE.oiv");
    let part_two = payload("PART TWO.oiv");
    assert_eq!(part_one.tool, "OpenIV");
    assert_eq!(part_two.tool, "OpenIV");
    assert!(
        part_one.choice_group.is_none() && part_two.choice_group.is_none(),
        "installer parts are cumulative, not a choice"
    );
    assert_eq!(payload("INSTALL - Darker Nights.oiv").tool, "OpenIV");
    assert_eq!(payload("UNINSTALL - Darker Nights.oiv").tool, "uninstall");
    assert_eq!(payload("INSTALL - Default Trash Density.oiv").tool, "OpenIV");
    assert_eq!(payload("INSTALL - More Trash Density.oiv").tool, "OpenIV");
    assert!(
        report
            .option_groups
            .iter()
            .any(|option| option.contains("Default Trash Density"))
            && report
                .option_groups
                .iter()
                .any(|option| option.contains("More Trash Density")),
        "the density folders are one level choice: {:?}",
        report.option_groups
    );
    assert!(
        report
            .option_groups
            .iter()
            .any(|option| option.contains("Optional Add-Ons")),
        "{:?}",
        report.option_groups
    );
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
}
