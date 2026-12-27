//! Tests of how a run copies mods: load order, install-root order, root overrides and skip patterns.

use crate::prelude::FixtureValue;
use super::super::materialize_profile_for_run;
use crate::prelude::*;
use super::*;

#[test]
fn materialize_profile_applies_enabled_mods_in_load_order()
{
    let game_root = test_root("materialize_load_order");
    let early_source = game_root.join("sources").join("early");
    let late_source = game_root.join("sources").join("late");
    let disabled_source = game_root.join("sources").join("disabled");
    let early_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("early")
        .join("mod.json");
    let late_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("late")
        .join("mod.json");
    let disabled_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("disabled")
        .join("mod.json");

    fs::create_dir_all(early_source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(late_source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::create_dir_all(disabled_source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::write(early_source.join("payload").join("shared.txt"), "early").expect("the test fixture is created before this assertion reads it");
    fs::write(late_source.join("payload").join("shared.txt"), "late").expect("the test fixture is created before this assertion reads it");
    fs::write(
        disabled_source.join("payload").join("disabled.txt"),
        "disabled",
    )
    .expect("the test fixture is created before this assertion reads it");

    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    write_test_mod_config(
        &early_config,
        "early",
        &early_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/order",
        },
    );
    write_test_mod_config(
        &late_config,
        "late",
        &late_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/order",
        },
    );
    write_test_mod_config(
        &disabled_config,
        "disabled",
        &disabled_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/order",
        },
    );
    write_profile_entries(
        &game_root,
        &[
            test_profile_entry("late", TestModState::Enabled, SECOND_LOAD_ORDER, &late_config),
            test_profile_entry("disabled", TestModState::Disabled, THIRD_LOAD_ORDER, &disabled_config),
            test_profile_entry("early", TestModState::Enabled, FIRST_LOAD_ORDER, &early_config),
        ],
    );

    let journal = materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

    assert_eq!(
        fs::read_to_string(game_root.join("modloader").join("order").join("shared.txt"))
            .expect("the test fixture is created before this assertion reads it"),
        "late"
    );
    assert!(
        !game_root
            .join("modloader")
            .join("order")
            .join("disabled.txt")
            .exists()
    );
    let journal_text = fs::read_to_string(journal).expect("the test fixture is created before this assertion reads it");
    let early_idx = journal_text.find("profile_mod=early|100").expect("the test fixture is created before this assertion reads it");
    let late_idx = journal_text.find("profile_mod=late|200").expect("the test fixture is created before this assertion reads it");
    assert!(early_idx < late_idx);
    assert!(!journal_text.contains("profile_mod=disabled"));
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn profile_root_override_disables_a_specific_install_root()
{
    let game_root = test_root("root_override");
    let source = game_root.join("sources").join("mod");
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("mod")
        .join("mod.json");
    fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("payload").join("file.txt"), "payload").expect("the test fixture is created before this assertion reads it");

    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    write_test_mod_config(
        &config,
        "mod",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/target",
        },
    );

    let mut overrides = BTreeMap::new();
    overrides.insert(
        "payload".to_string(),
        ProfileRootOverride {
            enabled: Some(false),
            target: None,
        },
    );
    let entry = ProfileModEntry {
        id: "mod".to_string(),
        enabled: true,
        load_order: FIRST_LOAD_ORDER,
        config: config.clone(),
        root_overrides: overrides,
    };
    write_profile_entries(&game_root, &[entry]);

    materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

    assert!(
        !game_root
            .join("modloader")
            .join("target")
            .join("file.txt")
            .exists(),
        "root disabled by profile override should not materialize"
    );
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn profile_root_override_retargets_a_specific_install_root()
{
    let game_root = test_root("root_retarget");
    let source = game_root.join("sources").join("mod");
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("mod")
        .join("mod.json");
    fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
    fs::write(source.join("payload").join("file.txt"), "payload").expect("the test fixture is created before this assertion reads it");

    ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
    write_test_mod_config(
        &config,
        "mod",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/target",
        },
    );

    let mut overrides = BTreeMap::new();
    overrides.insert(
        "payload".to_string(),
        ProfileRootOverride {
            enabled: None,
            target: Some("modloader/retargeted".to_string()),
        },
    );
    let entry = ProfileModEntry {
        id: "mod".to_string(),
        enabled: true,
        load_order: FIRST_LOAD_ORDER,
        config: config.clone(),
        root_overrides: overrides,
    };
    write_profile_entries(&game_root, &[entry]);

    materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

    // Files land at the profile's overridden target, not the mod's default.
    assert!(
        game_root
            .join("modloader")
            .join("retargeted")
            .join("file.txt")
            .exists(),
        "root should materialize at the profile-overridden target"
    );
    assert!(
        !game_root
            .join("modloader")
            .join("target")
            .join("file.txt")
            .exists(),
        "root should not materialize at the mod's default target"
    );
    remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
}

#[test]
fn a_run_copies_install_roots_in_their_configured_order()
{
    // The planner orders an overlay (a chosen variant beside the full tree)
    // after the tree it overlays, and mod.json keeps that order. A run
    // must copy roots in that order rather than re-sort them by source
    // name: `Alt` sorts before `Base`, so a name sort makes the base win.
    let game_root = test_root("run_root_order");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("Base")).fixture("create fixture");
    fs::create_dir_all(source.join("Alt")).fixture("create fixture");
    fs::write(source.join("Base").join("a.txd"), b"base").fixture("write fixture");
    fs::write(source.join("Base").join("b.txd"), b"base").fixture("write fixture");
    fs::write(source.join("Alt").join("a.txd"), b"alt").fixture("write fixture");
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("m")
        .join("mod.json");
    fs::create_dir_all(config.parent().fixture("config has a parent")).fixture("create fixture");
    let text = serde_json::json!({
        "version": 1,
        "id": "m",
        "package": source.display().to_string(),
        "source_root": source.display().to_string(),
        "enabled": true,
        "install_roots": [
            {"source": "Base", "target": "modloader/m", "kind": "modloader", "enabled": true},
            {"source": "Alt", "target": "modloader/m", "kind": "modloader", "enabled": true}
        ]
    });
    fs::write(&config, text.to_string()).fixture("write fixture");
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );

    materialize_profile_for_run(&game_root, "default").fixture("materialize the profile");

    let deployed = game_root.join("modloader").join("m");
    assert_eq!(
        fs::read(deployed.join("a.txd")).fixture("read overlaid file"),
        b"alt",
        "the later root (the overlay) wins the shared file"
    );
    assert_eq!(fs::read(deployed.join("b.txd")).fixture("read base file"), b"base");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn a_skip_pattern_with_a_folder_holds_back_the_file_whatever_the_root()
{
    // `profile-skip <profile> data/handling.cfg` was matched against the
    // file's path below its root's source. A root whose source is the
    // folder itself (here `payload` -> `data`) places the file as
    // `handling.cfg` below it, so the pattern never matched and the run
    // copied the file the user had asked it to hold back.
    let game_root = test_root("run_skip_folder_pattern");
    let source = game_root.join("sources").join("m");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("handling.cfg"), b"modded").fixture("write fixture");
    fs::write(source.join("payload").join("timecyc.dat"), b"modded").fixture("write fixture");
    fs::create_dir_all(game_root.join("data")).fixture("create fixture");
    fs::write(game_root.join("data").join("handling.cfg"), b"original").fixture("write fixture");
    ensure_state(&game_root).fixture("create state");
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("m")
        .join("mod.json");
    write_test_mod_config(
        &config,
        "m",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "data",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    crate::workspace::set_profile_skip_file(
        &game_root,
        "default",
        "data/handling.cfg",
        ProfileModActivation::Enabled,
    )
    .fixture("skip the file");

    let journal = materialize_profile_for_run(&game_root, "default").fixture("run");

    assert_eq!(
        fs::read(game_root.join("data").join("handling.cfg")).fixture("read"),
        b"original",
        "the skipped file is not copied"
    );
    assert_eq!(
        fs::read(game_root.join("data").join("timecyc.dat")).fixture("read"),
        b"modded",
        "the rest of the root still is"
    );
    crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
