//! Tests of the UI when a game's save strategy fails: no launch goes on with
//! the saves unprotected, and the user reads which strategy failed and why.

use super::*;
use crate::test_support::SaveGame;
use crate::window::ManagerWindow;
use eframe::egui;

fn open(game: &SaveGame) -> ManagerWindow
{
    let mut app = ManagerWindow::new(game.root.clone(), test_preferences());
    app.selected_profile = "p".to_string();
    app.last_error = None;
    return app;
}

fn assert_shows_the_strategy(app: &ManagerWindow)
{
    let shown = app.last_error.clone().unwrap_or_default();
    assert!(shown.contains("career-saves") && shown.contains("`saves` array"), "{shown}");
}

#[test]
fn a_managed_environment_launch_stops_with_the_strategys_error()
{
    let game = SaveGame::install("ui-saves-environment", "{}", "{}");
    let mut app = open(&game);

    let handled = app.try_request_managed_environment_launch(&egui::Context::default());

    assert!(handled, "the caller must not launch unmanaged");
    assert_shows_the_strategy(&app);
    drop(app);
    game.remove();
}

#[test]
fn an_environment_launch_goes_on_unmanaged_only_without_a_save_folder_or_when_asked()
{
    let game = SaveGame::install("ui-saves-unmanaged", "{}", "{}");
    let mut app = open(&game);
    app.save_panel.launch = crate::window::LaunchSaveSet::Shared;
    assert!(!app.try_request_managed_environment_launch(&egui::Context::default()));
    assert_eq!(app.last_error, None, "a launch on the shared saves asks no strategy");

    fs::remove_dir_all(game.live_saves()).fixture("the game has not saved yet");
    app.save_panel.launch = crate::window::LaunchSaveSet::Default;
    assert!(!app.try_request_managed_environment_launch(&egui::Context::default()));
    assert_eq!(app.last_error, None, "there is nothing to protect");
    drop(app);
    game.remove();
}

#[test]
fn play_stops_before_it_copies_a_mod_when_the_saves_cannot_be_kept()
{
    let game = SaveGame::install("ui-saves-play", "{}", r#"{"matches":false}"#);
    game.add_mod("mod", &["other.txt"]);

    let result = super::super::materialize_and_launch_profile(super::super::LaunchProfileRequest {
        game_root: &game.root,
        profile: "p",
        activate: false,
        variant: None,
        force: false,
    });

    let error = result.err().map_or_else(String::new, |error| return error.to_string());
    assert!(error.contains("career-saves"), "{error}");
    assert_eq!(game.deployed(), Vec::<String>::new());
    game.remove();
}

#[test]
fn the_saves_panel_shows_why_it_lists_no_saves()
{
    let game = SaveGame::install("ui-saves-panel", "{}", "{}");
    let overrides = crate::workspace::SavePolicyOverrides {
        save_root: Some(game.live_saves()),
        ..Default::default()
    };
    crate::workspace::set_profile_save_policy(&game.root, "p", &overrides).fixture("configure the folder");
    let mut app = open(&game);

    app.refresh_saves();

    assert!(app.save_panel.files.is_empty());
    assert_shows_the_strategy(&app);
    let in_the_list = app.save_panel.files_error.clone().unwrap_or_default();
    assert!(in_the_list.contains("career-saves"), "{in_the_list}");
    drop(app);
    game.remove();
}

#[test]
fn typed_backup_settings_stay_until_they_are_saved_or_another_profile_is_open()
{
    // "Snapshot now" reads everything again, and took what was typed with it.
    let game = SaveGame::install("ui-saves-typed", "{}", "{}");
    let mut app = open(&game);
    app.refresh_saves();
    assert!(!app.is_save_policy_changed(), "the fields begin with what is kept");
    app.inputs.save.retention_input = "7".to_string();
    assert!(app.is_save_policy_changed());

    app.snapshot_saves_now();
    assert_eq!(app.inputs.save.retention_input, "7");

    app.save_profile_save_policy_from_ui();
    assert!(!app.is_save_policy_changed(), "status: {}", app.status);
    assert_eq!(app.save_panel.policy.as_ref().map(|policy| return policy.retention), Some(7));

    app.inputs.save.retention_input = "9".to_string();
    app.selected_profile = "default".to_string();
    app.refresh_saves();
    assert!(!app.is_save_policy_changed(), "what was typed was about the other profile");
    drop(app);
    game.remove();
}

#[test]
fn the_saves_panel_shows_why_the_save_folder_could_not_be_looked_up()
{
    let game = SaveGame::install("ui-saves-panel-lookup", "{}", "{}");
    let mut app = open(&game);

    app.refresh_saves();

    assert_shows_the_strategy(&app);
    let in_the_list = app.save_panel.files_error.clone().unwrap_or_default();
    assert!(in_the_list.contains("career-saves"), "{in_the_list}");
    drop(app);
    game.remove();
}
