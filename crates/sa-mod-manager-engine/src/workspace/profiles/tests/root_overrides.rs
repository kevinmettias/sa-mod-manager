//! Tests of root overrides typed in another spelling and root targets a run would refuse.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_root_override_typed_in_another_case_or_separator_still_applies()
{
    // Roots are stored with forward slashes in their packaged case; the
    // run looks overrides up by that exact key. `cleo` or `Data\Maps`
    // typed on the command line must reach the root it names, and a
    // source no root has must be refused rather than reported as set.
    let root = test_root("profile_root_override_key");
    ensure_state(&root).fixture("create state");
    let config = state_directory(&root).join("mods").join("m").join("mod.json");
    fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
    let text = serde_json::json!({
        "version": 1,
        "id": "m",
        "package": root.join("m.zip").display().to_string(),
        "enabled": true,
        "install_roots": [
            {"source": "CLEO", "target": "cleo", "kind": "cleo", "enabled": true},
            {"source": "Data/Maps", "target": "data/maps", "kind": "game", "enabled": true}
        ]
    });
    fs::write(&config, text.to_string()).fixture("write fixture");
    let profile = ProfileJson {
        name: "default".to_string(),
        mods: vec![ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config.clone(),
            ..Default::default()
        }],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");

    for source in a_root_override_typed_in_another_case_or_separator_still_applies_cases()
    {
        let selector = ProfileRootSelector {
            profile_name: "default",
            mod_id: "m",
            source,
        };
        set_profile_root_override(&root, selector, ProfileRootEnabledState::from_bool(false))
            .fixture("disable the root");
    }
    let entry = load_profile_for_edit(&root, "default").fixture("read profile").mods.into_iter().next().expect("a mod in the profile");
    let roots = crate::planning::effective_install_roots(
        &read_mod_config_json(&config).fixture("read config").install_roots,
        &entry.root_overrides,
    );
    assert!(roots.is_empty(), "both roots are disabled: {:?}", roots.iter().map(|root| &root.source).collect::<Vec<_>>());

    let selector = ProfileRootSelector {
        profile_name: "default",
        mod_id: "m",
        source: "Textures",
    };
    assert!(
        set_profile_root_override(&root, selector, ProfileRootEnabledState::from_bool(false)).is_err(),
        "a root the mod does not have is refused"
    );
    remove_test_profile(&root);
}

/// Cases for `a_root_override_typed_in_another_case_or_separator_still_applies`, declared apart from the logic that reads them.
pub(super) fn a_root_override_typed_in_another_case_or_separator_still_applies_cases() -> Vec<&'static str>
{
    return vec!["cleo", r"Data\Maps"];
}

#[test]
fn a_root_target_in_the_managers_state_folder_is_refused_when_set()
{
    // `.sa-mod-manager/...` is inside the game folder, so the target was
    // stored, but every run blocks a copy into the manager's own state:
    // the root then deployed nothing, with no warning anywhere.
    let root = test_root("profile_root_target_state");
    ensure_state(&root).fixture("create state");
    let config = state_directory(&root).join("mods").join("m").join("mod.json");
    fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
    let text = serde_json::json!({
        "version": 1,
        "id": "m",
        "package": root.join("m.zip").display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "CLEO", "target": "cleo", "kind": "cleo", "enabled": true}]
    });
    fs::write(&config, text.to_string()).fixture("write fixture");
    let profile = ProfileJson {
        name: "default".to_string(),
        mods: vec![ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config.clone(),
            ..Default::default()
        }],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");
    let selector = ProfileRootSelector {
        profile_name: "default",
        mod_id: "m",
        source: "CLEO",
    };

    let refused = set_profile_root_target(&root, selector, ".SA-Mod-Manager/profiles");

    assert!(refused.is_err(), "the state folder is no deploy target");
    let entry = load_profile_for_edit(&root, "default").fixture("read profile").mods.into_iter().next().expect("a mod in the profile");
    assert!(entry.root_overrides.is_empty(), "nothing was stored: {:?}", entry.root_overrides);
    remove_test_profile(&root);
}

#[test]
fn a_root_target_outside_the_game_folder_is_refused_when_set()
{
    // A profile's root target was stored as typed. One that leaves the
    // game folder (`../outside`, a drive) was saved, then every run of the
    // profile failed part-way through copying it, while the conflict
    // views silently dropped the root. Like a patch target, it is checked
    // with the run's own rule when it is set.
    let root = test_root("profile_root_target_unsafe");
    ensure_state(&root).fixture("create state");
    let config = state_directory(&root).join("mods").join("m").join("mod.json");
    fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
    let text = serde_json::json!({
        "version": 1,
        "id": "m",
        "package": root.join("m.zip").display().to_string(),
        "enabled": true,
        "install_roots": [{"source": "CLEO", "target": "cleo", "kind": "cleo", "enabled": true}]
    });
    fs::write(&config, text.to_string()).fixture("write fixture");
    let profile = ProfileJson {
        name: "default".to_string(),
        mods: vec![ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config.clone(),
            ..Default::default()
        }],
        ..Default::default()
    };
    write_profile_json(&root, &profile).fixture("write profile");
    let selector = || ProfileRootSelector {
        profile_name: "default",
        mod_id: "m",
        source: "CLEO",
    };

    for unsafe_target in a_root_target_outside_the_game_folder_is_refused_when_set_cases()
    {
        assert!(
            set_profile_root_target(&root, selector(), unsafe_target).is_err(),
            "{unsafe_target} is refused"
        );
    }
    let entry = load_profile_for_edit(&root, "default").fixture("read profile").mods.into_iter().next().expect("a mod in the profile");
    assert!(entry.root_overrides.is_empty(), "nothing was stored: {:?}", entry.root_overrides);

    set_profile_root_target(&root, selector(), r"modloader\cleo").fixture("a target in the game folder");
    let entry = load_profile_for_edit(&root, "default").fixture("read profile").mods.into_iter().next().expect("a mod in the profile");
    assert_eq!(entry.root_overrides.get("CLEO").expect("a CLEO override").target.as_deref(), Some("modloader/cleo"));
    remove_test_profile(&root);
}

/// Cases for `a_root_target_outside_the_game_folder_is_refused_when_set`, declared apart from the logic that reads them.
pub(super) fn a_root_target_outside_the_game_folder_is_refused_when_set_cases() -> Vec<&'static str>
{
    return vec!["../outside", "C:/outside"];
}
