//! A run hands its load order to the loader the game's package declares,
//! whatever the package calls that loader's folder and config.

use super::*;
use crate::prelude::FixtureValue;
use crate::prelude::*;
use crate::test_support::{AddedPackages, MadeUpGame, StubGame};

const RUNTIME: &str = r#"
[[runtime]]
name = "Crate Loader"
asi = "crates.dll"
folder = "game/crates"
kind = "crate-loader"
capabilities = ["folder-priorities"]
config_file = "crates.ini"

[runtime.profiles]
default = "Default"
managed_prefix = "SAMM_"
section_prefix = "Profiles.{profile}."
rule_sections = ["Priority", "IgnoreMods", "IgnoreFiles"]
"#;

/// A mod of one file that installs into `target`.
fn write_mod(game_root: &Path, id: &str, target: &str, load_order: i32) -> ProfileModEntry
{
    let source = game_root.join("sources").join(id);
    fs::create_dir_all(source.join("payload")).fixture("create the mod");
    fs::write(source.join("payload").join("shared.txt"), id).fixture("write the mod");
    let config = state_directory(game_root).join("mods").join(id).join("mod.json");
    write_test_mod_config(&config, id, &source, TestModConfigRoot { source: "payload", target });
    return test_profile_entry(id, TestModState::Enabled, load_order, &config);
}

#[test]
fn a_run_writes_the_load_order_for_a_loader_with_a_folder_of_any_name()
{
    let fixture = test_root("declared_loader_folder");
    let game = StubGame {
        id: "crate-game",
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[("infrastructure", RUNTIME)],
    };
    game.write(&fixture.join("packages"));
    let game_root = fixture.join("game");
    game.install(&game_root);
    let loaded = AddedPackages::load(&fixture.join("packages"));
    ensure_state(&game_root).fixture("create the manager's state");
    // Alphabetical order is the opposite of the load order.
    let entries = [
        write_mod(&game_root, "early", "game/crates/zulu", FIRST_LOAD_ORDER),
        write_mod(&game_root, "late", "game/crates/alpha", SECOND_LOAD_ORDER),
        // Another game's loader folder is an ordinary folder here.
        write_mod(&game_root, "other", "modloader/plain", THIRD_LOAD_ORDER),
    ];
    write_profile_entries(&game_root, &entries);

    prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the run is prepared");

    let config = fs::read_to_string(game_root.join("game/crates/crates.ini"))
        .fixture("the run writes the loader's config");
    let priorities = crate::planning::LoaderRules::of_game(&game_root).parse_priorities_for(&config, "SAMM_default").by_folder;
    let priority = |folder: &str| return priorities.get(folder).copied();
    assert!(priority("zulu").is_some() && priority("zulu") < priority("alpha"), "{config}");
    assert_eq!(priority("plain"), None, "{config}");
    let warnings = preflight_profile(&game_root, "default", ForceMode::Unforced).fixture("preflight").warnings;
    assert!(
        warnings.iter().any(|line| {
            return line.contains("2 mod(s) install into game/crates/")
                && line.contains("Crate Loader is not installed");
        }),
        "the mods that need the loader are counted by its folder: {warnings:?}"
    );
    drop(loaded);
    remove_directory_if_exists(&fixture).fixture("remove fixture");
}

#[test]
fn a_run_uses_the_profile_names_and_argument_the_package_declares()
{
    let game = MadeUpGame::with_crate_loader("declared-loader-profile");
    game.add_mod("early", "early.txt", "crates/alpha");
    game.add_mod("late", "late.txt", "crates/zulu");

    let prepared = prepare_run(game.root(), "default", PrepareRunOptions::default()).fixture("the run is prepared");

    let config = fs::read_to_string(game.root().join("crates/crates.ini")).fixture("the loader's config");
    assert!(config.starts_with("[OWN_default/Order]"), "the game's own plugin renders it: {config}");
    assert_eq!(prepared.modloader_launch_args, vec!["-crates".to_string(), "OWN_default".to_string()]);
    let rules = crate::planning::LoaderRules::of_game(game.root());
    let profiles = rules.profiles().fixture("the loader keeps profiles");
    assert!(profiles.is_chosen_by(&["-plain".to_string()]));
    assert!(!profiles.is_chosen_by(&["-nomods".to_string()]), "another loader's argument means nothing here");
    assert_eq!(profiles.managed_sections(), "[OWN_*]");
    assert_eq!(profiles.priority_section_of("Main"), "Main/Order");
}

#[test]
fn a_loader_without_profiles_gets_no_config_and_no_argument()
{
    let fixture = test_root("loader_without_profiles");
    let (runtime, _) = RUNTIME.split_once("[runtime.profiles]").fixture("the profiles come last");
    let game = StubGame {
        id: "crate-game",
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[("infrastructure", runtime)],
    };
    game.write(&fixture.join("packages"));
    let game_root = fixture.join("game");
    game.install(&game_root);
    let loaded = AddedPackages::load(&fixture.join("packages"));
    ensure_state(&game_root).fixture("create the manager's state");
    let entries = [write_mod(&game_root, "only", "game/crates/only", FIRST_LOAD_ORDER)];
    write_profile_entries(&game_root, &entries);

    let prepared = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the run is prepared");

    assert!(game_root.join("game/crates/only/shared.txt").is_file(), "the mod itself is deployed");
    assert!(!game_root.join("game/crates/crates.ini").exists(), "nothing says how to write this config");
    assert!(prepared.modloader_launch_args.is_empty(), "{:?}", prepared.modloader_launch_args);
    drop(loaded);
    remove_directory_if_exists(&fixture).fixture("remove fixture");
}
