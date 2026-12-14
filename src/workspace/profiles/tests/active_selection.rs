//! Tests of choosing, persisting and resetting the active profile.

use super::*;

#[test]
fn active_profile_defaults_then_persists()
{
    let game_root = test_root("active_profile");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    assert_eq!(read_active_profile(&game_root), "default");

    create_profile(&game_root, "racing").expect("the test fixture is created before this assertion reads it");
    set_active_profile(&game_root, "racing").expect("the test fixture is created before this assertion reads it");
    assert_eq!(read_active_profile(&game_root), "racing");
    remove_test_profile(&game_root);
}

#[test]
fn set_active_rejects_unknown_profile()
{
    let game_root = test_root("active_unknown");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    let err = set_active_profile(&game_root, "ghost")
        .unwrap_err()
        .to_string();
    assert!(err.contains("profile json not found"));
    remove_test_profile(&game_root);
}

#[test]
fn deleting_active_profile_resets_active_to_default()
{
    let game_root = test_root("delete_active");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    create_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");
    set_active_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");

    delete_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");
    assert_eq!(read_active_profile(&game_root), "default");
    remove_test_profile(&game_root);
}
