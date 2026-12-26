//! Tests of the profile json round trip, the legacy override format, and edits landing in the file read.

use crate::prelude::FixtureValue;
use super::*;

pub(super) const SAMPLE_DISPLACED_LOAD_ORDER: i32 = 150;

#[test]
fn profile_json_round_trips_through_serde()
{
    let game_root = test_root("profile_round_trip");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    let mut root_overrides = BTreeMap::new();
    root_overrides.insert(
        "cleo".to_string(),
        ProfileRootOverride {
            enabled: Some(false),
            target: Some("CLEO_custom".to_string()),
        },
    );
    let mut launch_env = BTreeMap::new();
    launch_env.insert("SA_TEST".to_string(), "1".to_string());
    // A hand-added custom field the manager does not model.
    let mut extra = BTreeMap::new();
    extra.insert(
        "notes".to_string(),
        serde_json::Value::String("my custom profile note".to_string()),
    );
    let profile = ProfileJson {
        name: "roundtrip".to_string(),
        mods: vec![ProfileModEntry {
            id: "cleo".to_string(),
            enabled: true,
            load_order: SAMPLE_DISPLACED_LOAD_ORDER,
            config: game_root
                .join(".sa-mod-manager")
                .join("mods")
                .join("cleo")
                .join("mod.json"),
            root_overrides,
        }],
        launch_args: vec!["-windowed".to_string(), "-nointro".to_string()],
        launch_env,
        extra,
        game_root_override: Some(PathBuf::from("Z:/Custom Install")),
        variant: Some("iv-ce".to_string()),
        launch_executable: Some("PlayGTAIV.exe".to_string()),
        load_order_rules: vec![ProfileOrderRule {
            before: "cleo".to_string(),
            after: "modloader".to_string(),
            ..Default::default()
        }],
    };

    write_profile_json(&game_root, &profile).expect("the test fixture is created before this assertion reads it");
    let read = load_profile_for_edit(&game_root, "roundtrip").expect("the test fixture is created before this assertion reads it");

    assert_eq!(read.name, profile.name);
    assert_eq!(read.launch_args, profile.launch_args);
    assert_eq!(read.launch_env, profile.launch_env);
    assert_eq!(read.variant.as_deref(), Some("iv-ce"));
    assert_eq!(read.launch_executable.as_deref(), Some("PlayGTAIV.exe"));
    let [rule] = read.load_order_rules.as_slice() else {
        panic!("expected one load order rule, got {}", read.load_order_rules.len());
    };
    assert_eq!(rule.before, "cleo");
    let [entry] = read.mods.as_slice() else {
        panic!("expected one mod, got {}", read.mods.len());
    };
    assert_eq!(entry.id, "cleo");
    assert!(entry.enabled);
    assert_eq!(entry.load_order, SAMPLE_DISPLACED_LOAD_ORDER);
    let over = entry.root_overrides.get("cleo").expect("the test fixture is created before this assertion reads it");
    assert_eq!(over.enabled, Some(false));
    assert_eq!(over.target.as_deref(), Some("CLEO_custom"));
    // The unmodeled field survived the write/read round-trip.
    assert_eq!(
        read.extra.get("notes").and_then(serde_json::Value::as_str),
        Some("my custom profile note")
    );
    // A portable profile's explicit game root survives the round-trip instead
    // of being overwritten with the operating install.
    assert_eq!(
        read.game_root_override,
        Some(PathBuf::from("Z:/Custom Install"))
    );
    remove_test_profile(&game_root);
}

#[test]
fn legacy_bare_bool_root_override_still_reads()
{
    let game_root = test_root("legacy_override");
    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    let path = state_directory(&game_root)
        .join("profiles")
        .join("legacy.json");
    // Old on-disk format used a bare bool for the override value.
    fs::write(
        &path,
        concat!(
            "{\n",
            "  \"name\": \"legacy\",\n",
            "  \"mods\": [\n",
            "    { \"id\": \"cleo\", \"enabled\": true, \"load_order\": 100,\n",
            "      \"config\": \"x/mod.json\", \"root_overrides\": { \"CLEO\": false } }\n",
            "  ]\n",
            "}\n"
        ),
    )
    .expect("the test fixture is created before this assertion reads it");

    let read = load_profile_for_edit(&game_root, "legacy").expect("the test fixture is created before this assertion reads it");
    let over = read.mods.first().expect("the legacy mod").root_overrides.get("CLEO").expect("the test fixture is created before this assertion reads it");
    assert_eq!(over.enabled, Some(false));
    assert_eq!(over.target, None);
    remove_test_profile(&game_root);
}

#[test]
fn an_edit_writes_back_to_the_profile_file_it_read()
{
    // A profile copied in Explorer keeps the original's `name`. Editing
    // the copy must change the copy, not overwrite the original; and a
    // `name` that is a path must not move the write outside profiles/.
    let root = test_root("profile_edit_identity");
    ensure_state(&root).fixture("create state");
    let profiles = state_directory(&root).join("profiles");
    fs::write(profiles.join("default.json"), r#"{"name":"default","mods":[]}"#)
        .fixture("write original");
    let original = fs::read(profiles.join("default.json")).fixture("read original");
    fs::write(profiles.join("copy.json"), r#"{"name":"default","mods":[]}"#)
        .fixture("write copy");
    fs::write(profiles.join("dropped.json"), r#"{"name":"../escaped","mods":[]}"#)
        .fixture("write dropped-in profile");

    set_profile_variant(&root, "copy", Some("eflc".to_string())).fixture("edit the copy");
    assert_eq!(
        profile_variant(&root, "copy").fixture("read the copy"),
        Some("eflc".to_string()),
        "the edit lands in the file that was read"
    );
    assert_eq!(
        fs::read(profiles.join("default.json")).fixture("read original"),
        original,
        "the original profile is untouched"
    );

    set_profile_variant(&root, "dropped", Some("eflc".to_string()))
        .fixture("edit the dropped-in profile");
    assert!(
        !state_directory(&root).join("escaped.json").exists(),
        "a profile's name never moves a write outside profiles/"
    );
    assert_eq!(
        profile_variant(&root, "dropped").fixture("read"),
        Some("eflc".to_string())
    );
    remove_test_profile(&root);
}

#[test]
fn profile_json_refuses_duplicate_mod_ids()
{
    let game_root = test_root("profile_duplicate_mods");
    ensure_state(&game_root).expect("fixture state exists");
    let mut profile = ProfileJson {
        name: "duplicate".to_string(),
        ..Default::default()
    };
    for _ in 0..2
    {
        profile.mods.push(ProfileModEntry {
            id: "same-mod".to_string(),
            enabled: true,
            load_order: 0,
            config: game_root
                .join(".sa-mod-manager")
                .join("mods")
                .join("same-mod")
                .join("mod.json"),
            root_overrides: BTreeMap::new(),
        });
    }
    write_profile_json(&game_root, &profile).expect("fixture profile written");
    let error = load_profile_for_edit(&game_root, "duplicate").expect_err("duplicate mods are refused");
    assert!(error.to_string().contains("more than once"), "{error}");
    assert!(error.to_string().contains("same-mod"), "{error}");
    fs::remove_dir_all(&game_root).expect("remove the fixture");
}

#[test]
fn profile_json_refuses_normalized_duplicate_root_overrides()
{
    let game_root = test_root("profile_duplicate_root_overrides");
    ensure_state(&game_root).expect("fixture state exists");
    let mut root_overrides = BTreeMap::new();
    for source in ["CLEO", "cleo"]
    {
        root_overrides.insert(
            source.to_string(),
            ProfileRootOverride {
                enabled: Some(true),
                target: None,
            },
        );
    }
    let profile = ProfileJson {
        name: "duplicate-root".to_string(),
        mods: vec![ProfileModEntry {
            id: "mod".to_string(),
            enabled: true,
            load_order: 0,
            config: game_root
                .join(".sa-mod-manager")
                .join("mods")
                .join("mod")
                .join("mod.json"),
            root_overrides,
        }],
        ..Default::default()
    };
    write_profile_json(&game_root, &profile).expect("fixture profile written");
    let error = load_profile_for_edit(&game_root, "duplicate-root")
        .expect_err("duplicate normalized root overrides are refused");
    assert!(error.to_string().contains("more than once"), "{error}");
    assert!(error.to_string().contains("cleo"), "{error}");
    fs::remove_dir_all(&game_root).expect("remove the fixture");
}
