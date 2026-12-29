//! Tests of the selected profile's state after it is deleted or renamed.

use crate::prelude::FixtureValue;
use crate::window::ManagerWindow;
use super::*;

#[test]
fn after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state()
{
    // The action's own reload ran under the old name. A deleted or renamed
    // profile no longer exists, so the reload fell back to the first
    // profile (`classic`), and only then did the picker move: the UI
    // showed `classic`'s mods and separators under the new name, and the
    // next separator edit wrote them into that profile.
    let game_root = test_root("ui_profile_reselect");
    crate::workspace::ensure_state(&game_root).fixture("create state");
    for name in after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state_cases()
    {
        crate::workspace::create_profile(&game_root, name).fixture("create profile");
    }
    let state = crate::reporting::state_directory(&game_root);
    let separator = crate::workspace::Separator {
        id: "s1".to_string(),
        name: "Classic visuals".to_string(),
        position: 0,
    };
    crate::workspace::write_separators(&state, "classic", &[separator]).fixture("write separators");
    let mut ui = ManagerWindow::new(game_root.clone(), test_preferences());
    ui.selected_profile = "zz".to_string();
    ui.refresh();

    ui.delete_selected_profile("zz");

    assert_eq!(ui.selected_profile, "default");
    assert_eq!(
        ui.state.selected_profile.as_ref().map(|profile| profile.name.as_str()),
        Some("default")
    );
    assert!(ui.separators.is_empty(), "default has no separators");

    ui.selected_profile = "classic".to_string();
    ui.refresh();
    ui.inputs.profiles.rename = "renamed".to_string();
    ui.rename_selected_profile();

    assert_eq!(ui.selected_profile, "renamed");
    assert_eq!(
        ui.state.selected_profile.as_ref().map(|profile| profile.name.as_str()),
        Some("renamed")
    );
    assert_eq!(ui.separators.len(), 1, "the renamed profile's own separators");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn all_mods_switched_at_once_can_be_put_back_as_they_were()
{
    let game_root = test_root("ui_all_mods");
    crate::workspace::ensure_state(&game_root).fixture("create state");
    let path = state_directory(&game_root).join("profiles").join("default.json");
    let mods = r#"[{"id":"a","enabled":true,"load_order":1},{"id":"b","enabled":false,"load_order":2},{"id":"c","enabled":true,"load_order":3}]"#;
    fs::write(&path, format!(r#"{{"name":"default","mods":{mods}}}"#)).fixture("write profile");
    let mut ui = ManagerWindow::new(game_root.clone(), test_preferences());
    ui.selected_profile = "default".to_string();
    ui.refresh();
    let as_it_was = ["a".to_string(), "c".to_string()];
    assert_eq!((ui.mods_on(), ui.mods_to_put_back()), (as_it_was.to_vec(), None));

    ui.set_all_selected_profile_mods(ProfileModActivation::Disabled);
    assert!(ui.mods_on().is_empty(), "status: {}", ui.status);
    ui.set_all_selected_profile_mods(ProfileModActivation::Enabled);
    assert_eq!(ui.mods_on().len(), 3);
    assert_eq!(ui.mods_to_put_back(), Some(as_it_was.as_slice()), "off and on again is still about what was there before both");

    ui.put_back_mods();
    assert_eq!((ui.mods_on(), ui.mods_to_put_back()), (as_it_was.to_vec(), None));
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn the_fields_of_a_profile_begin_with_what_it_has()
{
    // They were empty, with what was kept in grey behind them: to save them as they stood
    // took the options of the profile away.
    let game_root = test_root("ui_start_fields");
    crate::workspace::ensure_state(&game_root).fixture("create state");
    let path = state_directory(&game_root).join("profiles").join("default.json");
    let kept = r#"{"name":"default","launch_args":["-mod","Real Skybox"],"launch_executable":"tools/start.exe"}"#;
    fs::write(&path, kept).fixture("write profile");
    let mut ui = ManagerWindow::new(game_root.clone(), test_preferences());
    ui.selected_profile = "default".to_string();
    ui.refresh();
    assert_eq!(ui.inputs.launch_args, r#"-mod "Real Skybox""#);
    assert_eq!(ui.inputs.launch_executable, "tools/start.exe");

    ui.save_launch_args();
    ui.save_launch_executable();
    let [arguments, program, _] = ui.saved_start();
    assert_eq!((arguments.as_str(), program.as_str()), (r#"-mod "Real Skybox""#, "tools/start.exe"));
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

/// Cases for `after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state`, declared apart from the logic that reads them.
pub(super) fn after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state_cases() -> Vec<&'static str>
{
    return vec!["classic", "zz"];
}
