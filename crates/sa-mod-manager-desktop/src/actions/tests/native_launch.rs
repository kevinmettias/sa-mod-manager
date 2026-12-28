//! Tests of native Play: rollback on a failed record, ModLoader profile activation, launch arguments, handed-off games and the Steam prompt hand-back.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use crate::window::ManagerWindow;
use super::*;

pub(super) const SAMPLE_LOAD_ORDER: i32 = 100;

#[test]
fn play_rolls_back_when_the_pending_run_record_cannot_be_written()
{
    // Play materializes the profile, then records the pending run that
    // lets a later session clean it up. A failed record write returned the
    // error as is: the game folder stayed modded with no record and no
    // rollback. (pending-runs/ is a plain file here, so the write fails.)
    let game_root = test_root("play_record_failure");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
    let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
    fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
    let mod_json = serde_json::json!({
        "version": 1, "id": "m", "package": source.display().to_string(),
        "source_root": source.display().to_string(), "enabled": true,
        "install_roots": [{"source": "payload", "target": "modloader/m", "kind": "modloader", "enabled": true}]
    });
    fs::write(&config, mod_json.to_string()).fixture("write config");
    let profile = serde_json::json!({
        "version": 1, "name": "default",
        "mods": [{"id": "m", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": config.display().to_string()}]
    });
    let profiles = game_root.join(".sa-mod-manager").join("profiles");
    fs::create_dir_all(&profiles).fixture("create profiles");
    fs::write(profiles.join("default.json"), profile.to_string()).fixture("write profile");
    fs::write(game_root.join(".sa-mod-manager").join("pending-runs"), b"not a directory")
        .fixture("block the pending-run records");

    let result = super::super::materialize_and_launch_profile(super::super::LaunchProfileRequest {
    game_root: &game_root,
    profile: "default",
    activate: false,
    variant: None,
    force: false,
});

    assert!(result.is_err(), "the record failure is reported");
    assert!(
        !game_root.join("modloader").join("m").join("m.txt").exists(),
        "the materialized profile is rolled back"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn a_ui_launch_activates_the_managed_modloader_profile_the_run_wrote()
{
    // The run writes the profile's ModLoader priorities, IgnoreMods and
    // IgnoreFiles into a managed `SAMM_<profile>` section; only `-modprof`
    // makes ModLoader use it. `prepare-run --launch` passed it, the UI's
    // Play never did, so ModLoader ran the user's own profile instead.
    let game_root = test_root("ui_launch_modprof");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    fs::create_dir_all(game_root.join("modloader")).fixture("create fixture");
    fs::write(
        game_root.join("modloader").join("modloader.ini"),
        "[Folder.Config]\nProfile = Default\n\n[Profiles.SAMM_default.Priority]\nmy_mod = 60\n",
    )
    .fixture("write fixture");

    use crate::actions::launch_arguments_after_run;
    let launched = launch_arguments_after_run(&game_root, "default", vec!["-windowed".to_string()]);

    assert_eq!(
        launched,
        vec!["-windowed".to_string(), "-modprof".to_string(), "SAMM_default".to_string()]
    );
    let own_choice = launch_arguments_after_run(&game_root, "default", vec!["-nomods".to_string()]);
    assert_eq!(own_choice, vec!["-nomods".to_string()], "the user's own mode wins");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn launch_args_typed_with_quotes_keep_a_spaced_argument_whole()
{
    // The Play tab split typed launch arguments at every space, so
    // `-mod "Real Skybox"` became `-mod`, `"Real` and `Skybox"`: the
    // game got a ModLoader mod name that does not exist.
    let game_root = test_root("ui_launch_args_quotes");
    fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let mut ui = ManagerWindow::new(game_root.clone(), test_preferences());
    ui.selected_profile = "default".to_string();
    ui.inputs.launch_args = r#"-mod "Real Skybox" -windowed"#.to_string();

    ui.save_launch_args();

    let profile = read_profile_json(
        &state_directory(&game_root).join("profiles").join("default.json"),
    )
    .fixture("read profile");
    assert_eq!(
        profile.launch_args,
        vec!["-mod".to_string(), "Real Skybox".to_string(), "-windowed".to_string()],
        "status: {}",
        ui.status
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[cfg(windows)]
#[test]
fn the_play_tab_cleans_up_after_the_game_a_launcher_handed_off_to()
{
    // The Play tab cleaned the run up as soon as the process it started
    // exited. A launcher, or a game Steam or the Rockstar launcher
    // restarts, exits at once and the game runs on in another process:
    // its mods were taken away under it.
    let game_root = test_root("ui_launch_handoff");
    let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
    let StaleUiRun { journal, materialized } = stale_ui_run(&game_root, "run-default-901.journal");
    let mut game = Command::new(game_root.join("gta_sa.exe"))
        .args(["/C", "ping", "-n", "4", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .fixture("the game the launcher handed off to");
    let launcher_exit = Command::new(&shell).args(["/C", "exit", "0"]).status().fixture("the launcher exits");
    let mut ui = ManagerWindow::new(game_root.clone(), test_preferences());
    ui.pending_journal = Some(journal.clone());

    ui.handle_game_exit(launcher_exit);
    ui.cleanup_finished_pending_runs();

    assert!(materialized.exists(), "the run stays while the game runs: {}", ui.status);
    game.wait().fixture("the game closes");
    // literal: allow: the fixture value is the specimen under judgment
    std::thread::sleep(crate::game_launch::handoff_grace() + Duration::from_millis(500)); // flakiness: allow: the sleep covers the launch handoff grace so cleanup can observe the game exit it then asserts
    ui.cleanup_finished_pending_runs();
    assert!(!materialized.exists(), "and is cleaned up once it has closed: {}", ui.status);
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn play_in_a_window_the_steam_prompt_opened_hands_the_profile_back_instead_of_launching()
{
    // Steam counts every process its launch prompt starts as the game,
    // the window included. A game started from the window left Steam
    // showing it as running after it closed, and Steam's Stop on the
    // window never finished. Play there makes the profile active and
    // closes the window; the prompt launches it.
    use eframe::egui;
    let game_root = test_root("ui_steam_prompt_play");
    crate::workspace::ensure_state(&game_root).fixture("create state");
    crate::workspace::create_profile(&game_root, "racing").fixture("create profile");
    let mut ui = ManagerWindow::new(game_root.clone(), test_preferences());
    let handoff = crate::window::SteamHandoff::to(None, game_root.clone());
    ui.open_for_steam(Some(handoff.clone()));
    ui.selected_profile = "racing".to_string();
    ui.refresh();

    let ctx = egui::Context::default();
    let output = ctx.run(egui::RawInput::default(), |ctx| ui.run_selected_target(ctx));

    assert!(handoff.is_play_requested(), "{}", ui.status);
    assert_eq!(read_active_profile(&game_root), "racing");
    assert!(ui.task.is_none() && ui.game_child.is_none(), "nothing starts from the window");
    let closes = output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .is_some_and(|viewport| viewport.commands.contains(&egui::ViewportCommand::Close));
    assert!(closes, "the window closes so the prompt can launch");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn another_game_is_not_handed_to_the_launcher_of_the_first()
{
    let first = test_root("ui_first_game");
    let second = test_root("ui_second_game");
    let mut ui = ManagerWindow::new(first.clone(), test_preferences());
    ui.open_for_steam(Some(crate::window::SteamHandoff::to(None, first.clone())));
    assert!(ui.steam_launcher().is_some());
    ui.inputs.game_root = second.display().to_string();
    assert!(ui.steam_launcher().is_none(), "its Play would start the first game");
    ui.inputs.game_root = first.display().to_string().replace("\\", "/");
    assert!(ui.steam_launcher().is_some());
    remove_directory_if_exists(&first).fixture("remove fixture");
    remove_directory_if_exists(&second).fixture("remove fixture");
}

#[test]
fn play_is_not_offered_again_while_the_game_runs()
{
    use eframe::egui;
    let game_root = test_root("ui_play_while_playing");
    crate::workspace::ensure_state(&game_root).fixture("create state");
    let mut ui = ManagerWindow::new(game_root.clone(), test_preferences());
    let handoff = crate::window::SteamHandoff::to(None, game_root.clone());
    ui.open_for_steam(Some(handoff.clone()));
    ui.game_watch = crate::window::GameWatch::found(crate::window::GameNow::default());

    let output = egui::Context::default().run(egui::RawInput::default(), |ctx| ui.run_selected_target(ctx));

    assert!(!handoff.is_play_requested(), "{}", ui.status);
    assert!(ui.status.contains("running already"), "{}", ui.status);
    let commands = output.viewport_output.get(&egui::ViewportId::ROOT).map(|viewport| return viewport.commands.clone()).unwrap_or_default();
    assert!(!commands.contains(&egui::ViewportCommand::Close), "the window stays");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
