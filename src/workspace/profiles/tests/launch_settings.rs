//! Tests of launch defaults, args and variants surviving profile edits.

use super::*;
use super::super::launch_settings::{resolve_launch_args, resolve_launch_environment};

#[test]
fn launch_defaults_apply_under_profile_settings()
{
    // Explicit defaults keep this independent of the developer's config file.
    let defaults = vec!["-nointro".to_string()];
    // A profile with its own args ignores the default; an empty profile uses it.
    assert_eq!(
        resolve_launch_args(vec!["-window".to_string()], &defaults),
        vec!["-window".to_string()]
    );
    assert_eq!(resolve_launch_args(Vec::new(), &defaults), defaults);

    // Env merges with the config default as the base; a profile key overrides.
    let default_env = BTreeMap::from([
        ("A".to_string(), "1".to_string()),
        ("B".to_string(), "1".to_string()),
    ]);
    let profile_env = BTreeMap::from([
        ("B".to_string(), "2".to_string()),
        ("C".to_string(), "3".to_string()),
    ]);
    let merged = resolve_launch_environment(profile_env, &default_env);
    assert_eq!(merged.get("A").map(String::as_str), Some("1"));
    assert_eq!(merged.get("B").map(String::as_str), Some("2"));
    assert_eq!(merged.get("C").map(String::as_str), Some("3"));
}

#[test]
fn launch_args_persist_and_survive_profile_edits()
{
    let game_root = test_root("launch_args");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    create_profile(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
    let expected = vec!["-windowed".to_string(), "-nointro".to_string()];
    set_profile_launch_args(&game_root, "windowed", expected.clone()).expect("the test fixture is created before this assertion reads it");

    let (args, _env) = profile_launch_settings(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
    assert_eq!(args, expected);

    set_profile_variant(&game_root, "windowed", Some("eflc".to_string())).expect("the test fixture is created before this assertion reads it");
    assert_eq!(
        profile_variant(&game_root, "windowed").expect("the test fixture is created before this assertion reads it").as_deref(),
        Some("eflc")
    );

    // Editing the mod list (add_mod reads then rewrites) must not drop launch args.
    let config = write_minimal_mod_config(&game_root, "cleo");
    add_mod_to_profile_json(&game_root, "windowed", &config).expect("the test fixture is created before this assertion reads it");
    let (after_edit, _) = profile_launch_settings(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
    assert_eq!(after_edit, expected);

    // Copy carries launch args to the new profile.
    copy_profile(&game_root, ProfileCopyRequest { source_name: "windowed", dest_name: "windowed_copy" }).expect("the test fixture is created before this assertion reads it");
    let (copied, _) = profile_launch_settings(&game_root, "windowed_copy").expect("the test fixture is created before this assertion reads it");
    assert_eq!(copied, expected);
    assert_eq!(
        profile_variant(&game_root, "windowed_copy").expect("the test fixture is created before this assertion reads it").as_deref(),
        Some("eflc")
    );
    set_profile_variant(&game_root, "windowed", None).expect("the test fixture is created before this assertion reads it");
    assert!(profile_variant(&game_root, "windowed").expect("the test fixture is created before this assertion reads it").is_none());
    remove_test_profile(&game_root);
}
