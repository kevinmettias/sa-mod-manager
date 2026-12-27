//! Tests of the `IgnoreMods` and `IgnoreFiles` lists a run writes for `ModLoader`.

use crate::prelude::FixtureValue;
use super::super::{extract_ignore_files, materialize_profile_for_run, loader_run_profile};
use crate::prelude::*;
use super::*;

/// A non-string ignore-list entry the fixture ignores.
pub(super) const SAMPLE_IGNORED_NUMBER: u32 = 42;

#[test]
fn ignore_files_are_pulled_from_profile_extra()
{
    let mut extra = BTreeMap::new();
    extra.insert(
        "ignore_files".to_string(),
        serde_json::json!(["*.dff", "  to_ignore/x.txd  ", "", SAMPLE_IGNORED_NUMBER]),
    );
    let files = extract_ignore_files(&extra);
    // Strings are trimmed and kept; blanks and non-string_list dropped.
    assert_eq!(
        files,
        vec!["*.dff".to_string(), "to_ignore/x.txd".to_string()]
    );
    // No key -> empty.
    assert!(extract_ignore_files(&BTreeMap::new()).is_empty());
}

#[test]
fn disabled_modloader_mod_is_written_as_ignoremods()
{
    let game_root = test_root("materialize_ignoremods");
    let on_source = game_root.join("sources").join("on");
    let off_source = game_root.join("sources").join("off");
    let on_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("on")
        .join("mod.json");
    let off_config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("off")
        .join("mod.json");
    fs::create_dir_all(on_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(off_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
    fs::write(on_source.join("payload").join("left.dff"), "on").fixture("the test fixture is created before this assertion reads it");
    fs::write(off_source.join("payload").join("right.dff"), "off").fixture("the test fixture is created before this assertion reads it");

    ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
    write_test_mod_config(
        &on_config,
        "on",
        &on_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/on_mod",
        },
    );
    write_test_mod_config(
        &off_config,
        "off",
        &off_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/off_mod",
        },
    );
    write_profile_entries(
        &game_root,
        &[
            test_profile_entry("on", TestModState::Enabled, FIRST_LOAD_ORDER, &on_config),
            // Disabled: its folder should be ignored, not materialized.
            test_profile_entry("off", TestModState::Disabled, SECOND_LOAD_ORDER, &off_config),
        ],
    );
    // A persistent install can leave a disabled mod's folder behind; that is
    // the case IgnoreMods exists for. A folder that was never materialized is
    // covered by `ignoremods_omits_folders_that_are_not_deployed`.
    fs::create_dir_all(game_root.join("modloader").join("off_mod"))
        .fixture("the test fixture is created before this assertion reads it");

    materialize_profile_for_run(&game_root, "default").fixture("the test fixture is created before this assertion reads it");

    let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini")).fixture("the test fixture is created before this assertion reads it");
    assert!(
        ini.contains("[Profiles.SAMM_default.IgnoreMods]"),
        "ini was:\n{ini}"
    );
    assert!(
        ini.contains("off_mod"),
        "disabled folder should be ignored; ini was:\n{ini}"
    );
    assert!(
        !ini.lines().any(|line| line.trim_start().starts_with("off_mod =")),
        "a disabled profile entry must not contribute a priority; ini was:\n{ini}"
    );
    // The disabled folder was pre-existing (a persistent install); the run
    // ignores it rather than treating it as materialized output.
    assert!(game_root.join("modloader").join("off_mod").exists());
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn a_disabled_modloader_folder_is_ignored_when_no_modloader_mod_is_enabled()
{
    // The managed section was written only when some enabled mod had a
    // ModLoader priority, and the launch activated it only when it held a
    // Priority section. With the profile's only ModLoader mod disabled
    // (its folder still in modloader/, as an adopted mod's is), nothing
    // was written and ModLoader loaded the disabled folder.
    let game_root = test_root("ignoremods_without_priorities");
    let off_source = game_root.join("sources").join("off");
    fs::create_dir_all(off_source.join("payload")).fixture("create fixture");
    fs::write(off_source.join("payload").join("right.dff"), "off").fixture("write fixture");
    ensure_state(&game_root).fixture("create state");
    let off_config = game_root.join(".sa-mod-manager").join("mods").join("off").join("mod.json");
    write_test_mod_config(
        &off_config,
        "off",
        &off_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/off_mod",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("off", TestModState::Disabled, FIRST_LOAD_ORDER, &off_config)],
    );
    fs::create_dir_all(game_root.join("modloader").join("off_mod")).fixture("create fixture");

    materialize_profile_for_run(&game_root, "default").fixture("run");

    let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
        .fixture("the run writes the managed section");
    assert!(ini.contains("[Profiles.SAMM_default.IgnoreMods]"), "ini was:\n{ini}");
    assert!(ini.contains("off_mod"), "ini was:\n{ini}");
    assert_eq!(
        loader_run_profile(&game_root, "default").as_deref(),
        Some("SAMM_default"),
        "the launch activates the section that ignores it"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn ignoremods_omits_folders_that_are_not_deployed()
{
    let game_root = test_root("ignore_missing_folder");
    let folder_loader = game_root.join("modloader");
    fs::create_dir_all(&folder_loader)
        .fixture("the test fixture is created before this assertion reads it");
    let overrides = BTreeMap::from([("Ghost Mod".to_string(), 0)]);
    let rendered = super::super::render_profile_loader_config(
    "",
    "default",
    super::super::FolderLoaderRender {
        entries: &[],
        folder_overrides: &overrides,
        ignore_files: &[],
        loader_root_folder: &folder_loader,
            loader_folders: &crate::planning::LoaderFolders::of_game(&game_root),
            rules: &crate::planning::LoaderRules::of_game(&game_root),
    },
)
    .fixture("render profile")
    .fixture("the profile is rendered");
    // ModLoader 0.3.9 crashes when IgnoreMods names a folder that does not
    // exist, so an override for a never-materialized folder must be dropped.
    assert!(!rendered.contains("Ghost Mod"), "ini was:\n{rendered}");
    assert!(!rendered.contains("IgnoreMods"), "ini was:\n{rendered}");
    remove_directory_if_exists(&game_root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn a_held_modloader_folder_already_in_place_is_ignored_not_ranked()
{
    // A run skips a mod held for review ("requires review before it can
    // run"), but its ModLoader settings still ranked the mod's folder and
    // never ignored it. A folder already in modloader/ (an adopted mod's)
    // then loaded, at the top priority, the moment the game started.
    let game_root = test_root("held_folder_in_place");
    let held_source = game_root.join("sources").join("held");
    fs::create_dir_all(held_source.join("payload")).fixture("create fixture");
    fs::write(held_source.join("payload").join("roads.txd"), "held").fixture("write fixture");
    ensure_state(&game_root).fixture("create state");
    let held_config = game_root.join(".sa-mod-manager").join("mods").join("held").join("mod.json");
    write_test_mod_config(
        &held_config,
        "held",
        &held_source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/held_mod",
        },
    );
    let mut config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&held_config).fixture("read config")).fixture("parse config");
    config
        .as_object_mut()
        .fixture("the mod config is a JSON object")
        .insert("review".to_string(), serde_json::Value::String("needs-review".to_string()));
    fs::write(&held_config, config.to_string()).fixture("hold the mod for review");
    write_profile_entries(
        &game_root,
        &[test_profile_entry("held", TestModState::Enabled, FIRST_LOAD_ORDER, &held_config)],
    );
    fs::create_dir_all(game_root.join("modloader").join("held_mod")).fixture("the folder is in place");

    // `--force` is how a run goes ahead past the review hold.
    materialize_profile_for_run_preflighted_with_force(
        &game_root,
        "default",
        Activation::LeaveInactive,
        ForceMode::Forced,
    )
    .fixture("run");

    let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
        .fixture("the run writes the managed section");
    let priorities = crate::planning::LoaderRules::of_game(&game_root).parse_priorities_for(&ini, "SAMM_default");
    assert!(!priorities.by_folder.contains_key("held_mod"), "a held mod is not ranked:\n{ini}");
    assert!(ini.contains("[Profiles.SAMM_default.IgnoreMods]"), "ini was:\n{ini}");
    assert!(ini.contains("held_mod"), "ModLoader skips the held folder:\n{ini}");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
