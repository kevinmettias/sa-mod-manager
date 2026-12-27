//! A save plugin that cannot name a file stops every deployment before it
//! copies anything, and is asked once per name while an operation runs.

use super::is_save_name;
use crate::planning::{PrepareRunOptions, hold_packages, prepare_run};
use crate::prelude::*;
use crate::test_support::{SAVE_FILE, SaveGame};

const KNOWS_NAMES: &str = r#"{"matches":true,"saves":[],"paths":[]}"#;
const NOT_A_SAVE: &str = r#"{"matches":false,"saves":[],"paths":[]}"#;

/// The error names the file, the strategy and what was wrong with its answer.
fn assert_names_the_strategy(error: &AppError)
{
    let text = error.to_string();
    for part in [SAVE_FILE, "career-saves", "boolean `matches`"]
    {
        assert!(text.contains(part), "`{part}` is missing: {text}");
    }
}

#[test]
fn a_run_copies_nothing_when_the_save_strategy_cannot_name_a_file()
{
    let game = SaveGame::install("save-names-run", "{}", NOT_A_SAVE);
    // The first mod is harmless and would be copied before the second.
    game.add_mod("first", &["first.txt"]);
    game.add_mod("second", &[SAVE_FILE]);

    let error = prepare_run(&game.root, "p", PrepareRunOptions::default()).expect_err("the run is refused");

    assert_names_the_strategy(&error);
    assert_eq!(game.deployed(), Vec::<String>::new());
    let journals = collect_files_recursive(&state_directory(&game.root).join("journals")).unwrap_or_default();
    assert!(journals.is_empty(), "no run was begun: {journals:?}");
    game.remove();
}

#[test]
fn an_install_copies_nothing_when_the_save_strategy_cannot_name_a_file()
{
    let game = SaveGame::install("save-names-install", "{}", NOT_A_SAVE);

    let error = game.apply_install(&["before.txt", SAVE_FILE]).expect_err("the install is refused");

    assert_names_the_strategy(&error);
    assert_eq!(game.deployed(), Vec::<String>::new());
    let interrupted = crate::planning::interrupted_install(&game.root).fixture("read the install lock");
    assert!(interrupted.is_none(), "the refused install left nothing to recover");
    game.remove();
}

#[test]
fn an_environment_is_not_built_when_the_save_strategy_cannot_name_a_file()
{
    let game = SaveGame::install("save-names-environment", "{}", NOT_A_SAVE);
    game.add_mod("mod", &["other.txt", SAVE_FILE]);

    let options = CowBuildOptions::default();
    let error = build_environment_with_options(&game.root, "p", options).expect_err("the build is refused");

    assert_names_the_strategy(&error);
    game.remove();
}

#[test]
fn a_file_the_strategy_calls_a_save_is_held_back_and_the_rest_is_deployed()
{
    let game = SaveGame::install("save-names-answered", KNOWS_NAMES, NOT_A_SAVE);
    game.add_mod("mod", &["other.txt", SAVE_FILE]);

    prepare_run(&game.root, "p", PrepareRunOptions::default()).fixture("the run is prepared");

    assert_eq!(game.deployed(), ["other.txt"]);
    game.remove();
}

#[test]
fn an_operation_asks_about_a_name_once()
{
    let game = SaveGame::install("save-names-once", KNOWS_NAMES, NOT_A_SAVE);
    {
        let _operation = hold_packages();
        assert!(is_save_name(&game.root, SAVE_FILE).fixture("the plugin answers"));
        fs::remove_file(game.plugin_module()).fixture("take the plugin's module away");

        assert!(is_save_name(&game.root, SAVE_FILE).fixture("the kept answer"));
        is_save_name(&game.root, "another.dat").expect_err("a new name needs the plugin");
    }

    is_save_name(&game.root, SAVE_FILE).expect_err("the answers end with the operation");
    game.remove();
}
