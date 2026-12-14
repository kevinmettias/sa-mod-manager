//! Tests of the selected profile's state after it is deleted or renamed.

use crate::prelude::FixtureValue;
use crate::ui::san_andreas_mod_ui::SanAndreasModUi;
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
    let mut ui = SanAndreasModUi::new(game_root.clone(), test_preferences());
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

/// Cases for `after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state`, declared apart from the logic that reads them.
pub(super) fn after_a_profile_is_deleted_or_renamed_the_ui_holds_the_selected_profiles_state_cases() -> Vec<&'static str>
{
    return vec!["classic", "zz"];
}
