//! Tests that a profile's title and description survive a copy without touching its id.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn profile_display_survives_copy_and_does_not_touch_the_id()
{
    let game_root = test_root("profile_display");
    ensure_state(&game_root).fixture("create state");
    create_profile(&game_root, "base").fixture("create profile");
    set_profile_display(
        &game_root,
        "base",
        Some("July Save — All Mods"),
        Some("The full July mod set."),
    )
    .fixture("set display");
    let display = read_profile_display(&game_root, "base").fixture("read display");
    assert_eq!(display.title.as_deref(), Some("July Save — All Mods"));
    assert_eq!(display.description.as_deref(), Some("The full July mod set."));
    assert!(profile_json_path(&game_root, "base").exists());

    copy_profile(
        &game_root,
        ProfileCopyRequest {
            source_name: "base",
            dest_name: "copy",
        },
    )
    .fixture("copy profile");
    let copied = read_profile_display(&game_root, "copy").fixture("read copy");
    assert_eq!(copied.title, display.title);
    assert_eq!(copied.description, display.description);
    remove_test_profile(&game_root);
}
