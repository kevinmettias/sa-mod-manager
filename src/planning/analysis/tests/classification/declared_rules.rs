//! Tests that a package is read by the rules of the game it is analyzed for: an
//! invented game that names its own folders, archives and words.

use super::super::super::readme::{has_generic_install_guidance, install_root_words};
use super::*;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};

const COMPATIBILITY: &str = r#"
[[manual_payload]]
extensions = ["crt"]
tool = "Crate Tool"
reason = "Crate Tool puts files into this archive"

[addon_packs]
official_folder = "packs/extra"
archive = "pack.crt"
placeholder_folders = ["stuff"]
list_file = "packs.txt"
message = "add {pack} to {list_file}"

[content]
archive_extensions = ["crt"]
script_folders = ["Hooks"]
mod_root_folders = ["Crates"]
replace_only_hint = "there is no add-on crate in this package"
install_mode_words = ["party", "crate club"]
"#;

const README: &str = "[loader]\nnames = []\n\n[instructions]\noptional_phrases = [\"for crate fans\"]\n";

/// What the invented game's rules make of a package with these files.
fn analyze_for_crate_game(name: &str, files: &[(&str, &str)]) -> PackageReport
{
    let fixture = test_fixture_root(name);
    let game = StubGame {
        id: "crate-game",
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[("compatibility", COMPATIBILITY), ("readme", README)],
    };
    game.write(&fixture.join("packages"));
    let game_root = fixture.join("game");
    game.install(&game_root);
    let _loaded = AddedPackages::load(&fixture.join("packages"));
    let package = fixture.join("package.zip");
    write_zip_package(&package, files);
    let report = analyze_package(&package, &game_root).fixture("the package is analyzed");
    let folders = install_root_words(&crate::game::GameContext::resolve(&game_root)).folders;
    assert_eq!(folders, ["hooks", "crates"], "the folders this game's package names");
    remove_fixture_tree(&fixture);
    return report;
}

#[test]
fn a_game_names_the_folders_that_hold_scripts_and_mods()
{
    let report = analyze_for_crate_game(
        "declared-folder-roots",
        &[
            ("Release/hooks/start.dat", "hook"),
            ("Crates/town/items.dat", "items"),
            ("scripts/other.dat", "text"),
            ("Mods/other/items.dat", "items"),
        ],
    );
    let notes: Vec<(&str, &str)> = report
        .install_candidates
        .iter()
        .flat_map(|candidate| {
            return candidate.notes.iter().map(|note| return (candidate.source_root.as_str(), note.as_str()));
        })
        .filter(|(_, note)| return note.starts_with("package scripts") || note.starts_with("package mods"))
        .collect();
    assert_eq!(
        notes,
        [
            ("Crates/town", "package mods load from Crates/<mod>"),
            ("Release/hooks", "package scripts load from the Hooks/ folder"),
        ]
    );
}

#[test]
fn a_game_names_its_own_ways_to_install_a_mod()
{
    let report = analyze_for_crate_game(
        "declared-install-modes",
        &[
            ("Car/SP/car.dat", "single"),
            ("Car/Party/car.dat", "party"),
            ("Boat/SP/boat.dat", "single"),
            ("Boat/Crate Club Files/boat.dat", "club"),
            ("Bike/SP/bike.dat", "single"),
            ("Bike/FiveM/bike.dat", "another game's client"),
            ("Van/Replace/van.dat", "replacement"),
        ],
    );
    for option in ["Car/SP", "Car/Party", "Boat/SP", "Boat/Crate Club Files"]
    {
        assert!(report.option_groups.iter().any(|group| return group == option), "{option}: {:?}", report.option_groups);
    }
    assert!(
        !report.option_groups.iter().any(|group| return group.starts_with("Bike/")),
        "{:?}",
        report.option_groups
    );
    assert!(report.context_hints.contains("there is no add-on crate in this package"), "{:?}", report.context_hints);
}

#[test]
fn a_game_names_the_tool_for_its_archives_and_the_packs_it_must_list()
{
    let report = analyze_for_crate_game(
        "declared-archive-tools",
        &[
            (
                "readme.txt",
                "Copy warehouse.dat into data/town.crt/stock\nCopy garage.dat into update.rpf/common\n",
            ),
            ("files/warehouse.dat", "text"),
            ("other/garage.dat", "text"),
            ("harbour/pack.crt", "archive"),
            ("stuff/pack.crt", "archive"),
            ("harbour/dlc.rpf", "archive"),
        ],
    );
    let step = |path: &str| {
        return report
            .manual_payloads
            .iter()
            .find(|payload| return payload.path == path)
            .map(|payload| return (payload.tool.as_str(), payload.reason.as_str()));
    };
    let (tool, reason) = step("files/warehouse.dat").fixture("the readme's file is a step");
    assert_eq!(tool, "Crate Tool");
    assert!(reason.contains("`data/town.crt/stock`") && reason.contains("with Crate Tool"), "{reason}");
    // No package names a tool that edits this archive in this game.
    let (tool, reason) = step("other/garage.dat").fixture("the readme's file is a step");
    assert_eq!(tool, "archive editor");
    assert!(!reason.contains("OpenIV"), "{reason}");
    assert_eq!(step("harbour/pack.crt"), Some(("Crate Tool", "add harbour to packs.txt")));
    assert_eq!(
        step("stuff/pack.crt"),
        Some(("Crate Tool", "Crate Tool puts files into this archive")),
        "a placeholder folder names no pack"
    );
    assert!(
        step("harbour/dlc.rpf").is_none_or(|(_, reason)| return !reason.contains("dlc")),
        "another game's pack archive is an ordinary file here"
    );
}

#[test]
fn a_game_names_the_phrases_that_offer_an_extra()
{
    let report = analyze_for_crate_game(
        "declared-readme-phrases",
        &[
            ("readme.txt", "For crate fans copy the neon folder\n\nFor RoSA copy the sepia folder\n"),
            ("neon/a.txt", "text"),
            ("sepia/b.txt", "text"),
        ],
    );
    let action = |word: &str| {
        return report
            .readme_instructions
            .iter()
            .find(|instruction| return instruction.text.contains(word))
            .map(|instruction| return instruction.action.clone());
    };
    assert_eq!(action("neon"), Some(ReadmeAction::Optional), "{:?}", report.readme_instructions);
    assert_ne!(action("sepia"), Some(ReadmeAction::Optional), "{:?}", report.readme_instructions);
}

#[test]
fn a_line_about_an_installer_file_is_guidance_only_for_a_game_with_that_installer()
{
    let extensions = ["crp".to_string()];
    assert!(has_generic_install_guidance("then select the .crp file", &extensions));
    assert!(!has_generic_install_guidance("then select the oiv file", &extensions));
    assert!(!has_generic_install_guidance("then select the escrp file", &extensions));
}
