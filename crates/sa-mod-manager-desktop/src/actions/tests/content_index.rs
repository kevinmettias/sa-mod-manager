//! Tests that the content scan shows the winners a run deploys, whoever decides them.

use eframe::egui;
use std::time::{Duration, Instant};
use crate::prelude::FixtureValue;
use crate::prelude::*;
use crate::test_support::{AddedPackages, StubGame};
use crate::window::ManagerWindow;
use super::*;

const SHARED_TARGET: &str = "data/shared.cfg";
const CONFLICTS: &str = "[conflicts]\nstrategy = \"eighth-conflicts\"\n";
const STRATEGIES: &str =
    "[[strategy]]\nid = \"eighth-conflicts\"\nconcern = \"conflicts\"\nplugin = \"strategy-eighth.stub\"\n";

/// A game whose conflict strategy is a plugin that gives every request `answer`.
fn write_strategy_game(root: &Path, answer: &str) -> PathBuf
{
    let game = StubGame {
        id: "strategy-eighth",
        operations: &["resolve_conflicts"],
        needle: "",
        accepted: answer,
        refused: answer,
        capabilities: &[("strategies", STRATEGIES), ("conflicts", CONFLICTS)],
    };
    game.write(&root.join("packages"));
    let game_root = root.join("game");
    game.install(&game_root);
    return game_root;
}

/// Two mods that both provide the shared file; `zeta` loads last.
fn write_two_providers(game_root: &Path)
{
    for id in ["alpha", "zeta"]
    {
        let state = state_directory(game_root);
        let source = state.join("library").join(id).join("source");
        fs::create_dir_all(source.join("payload")).fixture("create source");
        fs::write(source.join("payload").join("shared.cfg"), id).fixture("write payload");
        let config = state.join("mods").join(id).join("mod.json");
        fs::create_dir_all(config.parent().fixture("config folder")).fixture("create config folder");
        let document = serde_json::json!({
            "version": 1,
            "id": id,
            "package": id,
            "enabled": true,
            "source_root": source,
            "install_roots": [{"source": "payload", "target": "data", "kind": "direct-managed", "enabled": true, "optional": false}],
        });
        fs::write(&config, document.to_string()).fixture("write config");
        crate::workspace::add_mod_to_profile_json(game_root, "default", &config).fixture("add to the profile");
    }
}

#[test]
fn the_content_scan_shows_the_winner_the_conflict_plugin_chose()
{
    let root = test_root("ui_content_strategy_winner");
    let answer = format!(r#"{{"decisions":[{{"target":"{SHARED_TARGET}","winner":"alpha"}}]}}"#);
    let game_root = write_strategy_game(&root, &answer);
    let packages = AddedPackages::load(&root.join("packages"));
    write_two_providers(&game_root);
    let mut ui = ManagerWindow::new(game_root, test_preferences());

    ui.scan_content_now();

    let index = ui.content.index.as_ref().fixture("the scan builds an index");
    let entry = index.entries.iter().find(|entry| return entry.target == SHARED_TARGET).fixture("the shared file");
    assert_eq!(entry.providers, ["alpha", "zeta"]);
    assert_eq!(entry.winner(), "alpha", "zeta loads last, but the plugin chose alpha");
    let flags = ui.content.flags.as_ref().fixture("the marks of the mods");
    let marks = |id: &str| return flags.get(id).map(|flags| return (flags.overwrites_others, flags.overwritten));
    assert_eq!((marks("alpha"), marks("zeta")), (Some((true, false)), Some((false, true))), "the marks tell the chosen winner");
    drop(packages);
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn a_content_scan_the_conflict_plugin_refuses_shows_no_winners()
{
    let root = test_root("ui_content_strategy_refused");
    let answer = format!(r#"{{"decisions":[{{"target":"{SHARED_TARGET}","winner":"stranger"}}]}}"#);
    let game_root = write_strategy_game(&root, &answer);
    let packages = AddedPackages::load(&root.join("packages"));
    write_two_providers(&game_root);
    let mut ui = ManagerWindow::new(game_root, test_preferences());

    ui.scan_content_now();

    assert!(ui.content.index.is_none(), "a run is refused, so no copy wins");
    let reason = ui.content.failure.fixture("the page says why");
    assert!(reason.contains("not one of its providers"), "{reason}");
    drop(packages);
    remove_directory_if_exists(&root).fixture("remove fixture");
}

/// Let the window work as it does each frame until the files are read.
fn watch_to_the_end(ui: &mut ManagerWindow, context: &egui::Context)
{
    let started = Instant::now();
    ui.watch_content(context);
    while ui.content.scan.is_running()
    {
        assert!(started.elapsed() < Duration::from_secs(20), "the scan never ended");
        std::thread::sleep(Duration::from_millis(2));
        ui.watch_content(context);
    }
}

#[test]
fn the_files_are_read_without_a_click_and_stay_until_they_are_read_again()
{
    let root = test_root("ui_content_reads_itself");
    let answer = format!(r#"{{"decisions":[{{"target":"{SHARED_TARGET}","winner":"alpha"}}]}}"#);
    let game_root = write_strategy_game(&root, &answer);
    let packages = AddedPackages::load(&root.join("packages"));
    write_two_providers(&game_root);
    let mut ui = ManagerWindow::new(game_root, test_preferences());
    let context = egui::Context::default();
    assert!(ui.content.index.is_none());

    watch_to_the_end(&mut ui, &context);
    assert!(ui.content.index.is_some(), "{:?}", ui.content.failure);

    ui.reload_state().fixture("reload");
    assert!(ui.content.index.is_some(), "a switched mod does not empty the page");
    ui.watch_content(&context);
    assert!(ui.content.scan.is_running(), "but its files are read again");
    watch_to_the_end(&mut ui, &context);

    ui.selected_profile = "another".to_string();
    ui.outdate_content();
    assert!(ui.content.index.is_none() && ui.content.flags.is_none(), "another profile has other files");
    drop(packages);
    remove_directory_if_exists(&root).fixture("remove fixture");
}
