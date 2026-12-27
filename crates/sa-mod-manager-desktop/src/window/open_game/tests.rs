use super::*;
use crate::prelude::{AppError, FixtureValue, PathBuf, fs};
use crate::preferences::UiPreferences;
use crate::window::{ConfirmAction, PendingConfirm};
use crate::workspace::CowLaunchReport;
use eframe::egui;

/// A made-up install with the profiles `default` and `other`.
fn game(name: &str) -> PathBuf
{
    let root = crate::test_support::test_fixture_root(name);
    fs::create_dir_all(&root).fixture("create the game folder");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write the executable");
    crate::workspace::ensure_state(&root).fixture("create the state folder");
    for profile in ["default", "other"]
    {
        let _ = crate::workspace::create_profile(&root, profile);
    }
    return root;
}

fn window(root: &std::path::Path) -> ManagerWindow
{
    let mut ui = ManagerWindow::new(root.to_path_buf(), UiPreferences::default());
    ui.follow_open_game();
    return ui;
}

fn launched() -> CowLaunchReport
{
    return CowLaunchReport { profile: "default".to_string(), environment_root: String::new(), pid: 1, exit_code: None };
}

#[test]
fn a_save_set_chosen_for_the_next_launch_is_for_one_launch()
{
    let root = game("launch-choice");
    let mut ui = window(&root);
    ui.save_panel.launch = LaunchSaveSet::Shared;
    ui.apply_environment_launched(Err(AppError::Usage("the game is missing".to_string())));
    assert_eq!(ui.save_panel.launch, LaunchSaveSet::Shared, "nothing was launched yet");
    ui.apply_environment_launched(Ok(launched()));
    assert_eq!(ui.save_panel.launch, LaunchSaveSet::Default);

    // A launch in a save session says only at its end that it failed.
    let named = || return LaunchSaveSet::Named("tries".to_string());
    ui.save_panel.launch = named();
    ui.use_launch_choice();
    assert_eq!(ui.save_panel.launch, LaunchSaveSet::Default);
    ui.give_launch_choice_back();
    assert_eq!(ui.save_panel.launch, named());
    ui.use_launch_choice();
    ui.save_panel.launch = LaunchSaveSet::Shared;
    ui.give_launch_choice_back();
    assert_eq!(ui.save_panel.launch, LaunchSaveSet::Shared, "what was chosen since counts");
    fs::remove_dir_all(&root).fixture("remove the game folder");
}

#[test]
fn what_was_allowed_for_one_profile_is_not_allowed_for_the_next()
{
    let root = game("allowed-for-a-profile");
    let mut ui = window(&root);
    ui.save_panel.launch = LaunchSaveSet::Shared;
    ui.save_panel.force_restore = true;
    ui.force_preflight = true;
    ui.trash_checked = true;
    ui.follow_open_game();
    assert!(ui.force_preflight, "nothing else was opened");
    ui.selected_profile = "other".to_string();
    ui.follow_open_game();
    assert_eq!(ui.save_panel.launch, LaunchSaveSet::Default);
    assert!(!ui.save_panel.force_restore && !ui.force_preflight);
    assert!(ui.trash_checked, "the trash is the game's, not the profile's");
    fs::remove_dir_all(&root).fixture("remove the game folder");
}

#[test]
fn another_game_is_not_shown_the_lists_of_the_one_before()
{
    let first = game("lists-first-game");
    let second = game("lists-second-game");
    let mut ui = window(&first);
    ui.refresh_trash();
    ui.save_panel.sessions_checked = true;
    ui.state_backups_checked = true;
    ui.state_backup_selected = "a-backup".to_string();
    ui.save_panel.diff_from = Some("a-revision".to_string());
    ui.vfs_accept_writes = true;
    ui.inputs.game_root = second.display().to_string();
    ui.follow_open_game();
    assert!(!ui.trash_checked && !ui.save_panel.sessions_checked && !ui.state_backups_checked);
    assert!(ui.state_backup_selected.is_empty() && ui.save_panel.diff_from.is_none() && !ui.vfs_accept_writes);
    for root in [first, second]
    {
        fs::remove_dir_all(&root).fixture("remove the game folder");
    }
}

#[test]
fn a_dropped_folder_opens_no_game_under_an_open_question()
{
    let first = game("drop-first-game");
    let second = game("drop-second-game");
    let mut ui = window(&first);
    let drop_second = |ui: &mut ManagerWindow| {
        let file = egui::DroppedFile { path: Some(second.clone()), ..Default::default() };
        let input = egui::RawInput { dropped_files: vec![file], ..Default::default() };
        let _ = egui::Context::default().run(input, |context| ui.handle_file_drops(context));
        return ui.game_root();
    };
    ui.request_confirm(PendingConfirm {
        title: "Empty the trash".to_string(),
        message: "2 things".to_string(),
        confirm_label: "Empty".to_string(),
        action: ConfirmAction::EmptyTrash,
    });
    assert!(ui.is_asking() && !ui.can_find());
    assert_eq!(drop_second(&mut ui), first);
    assert!(ui.status.contains("drop it again"), "{}", ui.status);
    ui.pending_confirm = None;
    ui.save_editor.open = true;
    assert_eq!(drop_second(&mut ui), first, "a save of this game is being edited");
    ui.save_editor.open = false;
    assert_eq!(drop_second(&mut ui), second);
    for root in [first, second]
    {
        fs::remove_dir_all(&root).fixture("remove the game folder");
    }
}
