//! Tests of copy, rename and delete, and of the companion files that follow them.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn copy_rename_delete_lifecycle_and_default_is_protected()
{
    let game_root = test_root("profile_lifecycle");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    create_profile(&game_root, "base").expect("the test fixture is created before this assertion reads it");

    copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" }).expect("the test fixture is created before this assertion reads it");
    assert!(profile_json_path(&game_root, "clone").exists());
    assert!(copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" }).is_err()); // no clobber

    rename_profile(&game_root, ProfileRenameRequest { old_name: "clone", new_name: "renamed" }).expect("the test fixture is created before this assertion reads it");
    assert!(!profile_json_path(&game_root, "clone").exists());
    assert!(profile_json_path(&game_root, "renamed").exists());

    delete_profile(&game_root, "renamed").expect("the test fixture is created before this assertion reads it");
    assert!(!profile_json_path(&game_root, "renamed").exists());

    assert!(delete_profile(&game_root, "default").is_err());
    assert!(rename_profile(&game_root, ProfileRenameRequest { old_name: "default", new_name: "x" }).is_err());
    remove_test_profile(&game_root);
}

#[test]
fn separators_and_modloader_priorities_follow_copy_rename_and_delete()
{
    // Both live beside the profile, keyed by its name. A copy started
    // without them (its ModLoader priorities differed from the source's),
    // a rename left them under the old name, and a delete left them for a
    // later profile of the same name to inherit.
    let game_root = test_root("profile_companions");
    ensure_state(&game_root).fixture("create state");
    create_profile(&game_root, "base").fixture("create profile");
    let state = state_directory(&game_root);
    let separator = crate::workspace::Separator {
        id: "s1".to_string(),
        name: "Visuals".to_string(),
        position: 0,
    };
    crate::workspace::write_separators(&state, "base", &[separator]).fixture("write separators");
    crate::workspace::write_modloader_overrides(
        &state,
        "base",
        &BTreeMap::from([("skygfx".to_string(), SAMPLE_PRIORITY)]),
    )
    .fixture("write priorities");
    let companions = |profile: &str| {
        return (
            crate::workspace::read_separators(&state, profile).len(),
            crate::workspace::read_modloader_overrides(&state, profile).get("skygfx").copied(),
        );
    };

    copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" })
        .fixture("copy");
    assert_eq!(companions("clone"), (1, Some(SAMPLE_PRIORITY)), "a copy carries them");
    assert_eq!(companions("base"), (1, Some(SAMPLE_PRIORITY)), "the source keeps them");

    rename_profile(&game_root, ProfileRenameRequest { old_name: "clone", new_name: "renamed" })
        .fixture("rename");
    assert_eq!(companions("renamed"), (1, Some(SAMPLE_PRIORITY)), "a rename moves them");
    assert_eq!(companions("clone"), (0, None), "nothing stays under the old name");

    delete_profile(&game_root, "renamed").fixture("delete");
    create_profile(&game_root, "renamed").fixture("create again");
    assert_eq!(companions("renamed"), (0, None), "a new profile starts clean");
    remove_test_profile(&game_root);
}
