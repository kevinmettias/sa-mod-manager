//! A run hands its load order to the loader the game's package declares,
//! whatever the package calls that loader's folder and config.

use super::*;
use crate::prelude::FixtureValue;
use crate::prelude::*;
use crate::test_support::{AddedPackages, StubGame};

const RUNTIME: &str = r#"
[[runtime]]
name = "Crate Loader"
asi = "crates.dll"
folder = "game/crates"
kind = "crate-loader"
capabilities = ["folder-priorities"]
config_file = "crates.ini"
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
    let priorities = crate::planning::parse_modloader_priorities_for(&config, "SAMM_default").by_folder;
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
