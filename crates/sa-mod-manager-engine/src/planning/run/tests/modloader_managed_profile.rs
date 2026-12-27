//! Tests of the managed `ModLoader` profile: activation, `-modprof` selection, and keeping the user's own ini settings.

use crate::prelude::FixtureValue;
use crate::test_support::LoaderGame;
use super::super::{materialize_profile_for_run, loader_run_profile};
use crate::prelude::*;
use super::*;

#[test]
fn user_modloader_flags_suppress_our_modprof()
{
    let game = LoaderGame::installed("user_modloader_flags_suppress_our_modpro");
    // A user who set any ModLoader mode keeps it; we don't append a dead -modprof.
    for arg in user_modloader_flags_suppress_our_modprof_cases()
    {
        assert!(
            game.profiles().is_chosen_by(&[arg.to_string()]),
            "{arg}"
        );
    }
    // Unrelated args leave us free to add -modprof.
    assert!(!game.profiles().is_chosen_by(&[
        "-nointro".to_string(),
        "-windowed".to_string()
    ]));
    assert!(!game.profiles().is_chosen_by(&[]));
}

/// Cases for `user_modloader_flags_suppress_our_modprof`, declared apart from the logic that reads them.
pub(super) fn user_modloader_flags_suppress_our_modprof_cases() -> Vec<&'static str>
{
    return vec!["-nomods", "-NoMods", "-mod", "-modprof"];
}

#[test]
fn activate_sets_folder_config_profile_without_self_parent()
{
    let game_root = test_root("materialize_activate");
    let source = game_root.join("sources").join("one");
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("one")
        .join("mod.json");
    fs::create_dir_all(source.join("payload"))
        .fixture("the test fixture is created before this assertion reads it");
    fs::write(source.join("payload").join("one.dff"), "1")
        .fixture("the test fixture is created before this assertion reads it");
    ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
    write_test_mod_config(
        &config,
        "one",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/one_mod",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("one", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );

    materialize_profile_for_run_preflighted_with_force(
        &game_root,
        "default",
        Activation::Activate,
        ForceMode::Unforced,
    )
    .fixture("the test fixture is created before this assertion reads it");

    let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
        .fixture("the test fixture is created before this assertion reads it");
    assert!(ini.contains("[Folder.Config]"), "ini was:\n{ini}");
    assert!(ini.contains("Profile = SAMM_default"), "ini was:\n{ini}");
    assert!(ini.contains("Parents = Default"), "ini was:\n{ini}");
    assert!(!ini.contains("Parents = SAMM_default"), "self-parent must be avoided");
    remove_directory_if_exists(&game_root)
        .fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn a_legacy_encoded_modloader_ini_keeps_the_users_settings()
{
    // modloader.ini was read as UTF-8 only. One saved in the system code
    // page (a folder name with an accent) failed to read, was treated as
    // absent, and the run wrote a fresh file over it: the user's own
    // profile and IgnoreMods were gone for the session.
    let game_root = test_root("modloader_ini_cp1252");
    let source = game_root.join("sources").join("on");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("left.dff"), "on").fixture("write fixture");
    ensure_state(&game_root).fixture("create state");
    let config = game_root.join(".sa-mod-manager").join("mods").join("on").join("mod.json");
    write_test_mod_config(
        &config,
        "on",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/on_mod",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("on", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    fs::create_dir_all(game_root.join("modloader").join("Carros \u{c7}")).fixture("create fixture");
    let ini_path = game_root.join("modloader").join("modloader.ini");
    fs::write(
        &ini_path,
        b"[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.IgnoreMods]\r\nCarros \xC7\r\n",
    )
    .fixture("write a cp1252 ini");

    materialize_profile_for_run(&game_root, "default").fixture("run");

    let bytes = fs::read(&ini_path).fixture("read ini");
    let contains = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
    assert!(contains(b"Profile = Mine\r\n"), "keeps its CRLF lines: {}", String::from_utf8_lossy(&bytes));
    assert!(!bytes.windows(PAIR_WINDOW).any(|pair| matches!(pair, [before, b'\n'] if *before != b'\r')), "no bare LF");
    assert!(contains(b"[Profiles.Mine.IgnoreMods]"), "{}", String::from_utf8_lossy(&bytes));
    assert!(contains(b"Carros \xC7"), "the name keeps its code page bytes");
    assert!(contains(b"[Profiles.SAMM_default.Priority]"), "{}", String::from_utf8_lossy(&bytes));
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn no_modloader_mods_writes_no_profile_and_no_modprof()
{
    let game_root = test_root("materialize_no_ml");
    let source = game_root.join("sources").join("cleo_only");
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("cleo_only")
        .join("mod.json");
    fs::create_dir_all(source.join("payload")).fixture("the test fixture is created before this assertion reads it");
    fs::write(source.join("payload").join("script.cs"), "x").fixture("the test fixture is created before this assertion reads it");

    ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
    // A CLEO-only mod targets CLEO/, never a modloader sandbox.
    write_test_mod_config(
        &config,
        "cleo_only",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "CLEO",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("cleo_only", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );

    materialize_profile_for_run(&game_root, "default").fixture("the test fixture is created before this assertion reads it");

    // No modloader mods -> no managed profile written, so nothing to activate.
    assert!(!game_root.join("modloader").join("modloader.ini").exists());
    assert_eq!(loader_run_profile(&game_root, "default"), None);
    remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn a_run_does_not_inherit_a_managed_profile_left_active()
{
    // `prepare-run pa --activate` then `cleanup-run --keep-ini` leaves
    // `SAMM_pa` active. The next run's managed profile took the active
    // profile as its parent, and ModLoader adds a parent's IgnoreMods to
    // its child's: a mod pa disabled was ignored in every later run.
    let game_root = test_root("managed_parent_left_active");
    let source = game_root.join("sources").join("roads");
    fs::create_dir_all(source.join("payload")).fixture("create fixture");
    fs::write(source.join("payload").join("roads.txd"), "roads").fixture("write fixture");
    ensure_state(&game_root).fixture("create state");
    let config = game_root.join(".sa-mod-manager").join("mods").join("roads").join("mod.json");
    write_test_mod_config(
        &config,
        "roads",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/roads",
        },
    );
    write_profile_entries(
        &game_root,
        &[test_profile_entry("roads", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    fs::create_dir_all(game_root.join("modloader")).fixture("create modloader");
    fs::write(
        game_root.join("modloader").join("modloader.ini"),
        "[Profiles.SAMM_pa.Config]\nParents = Default\n\n[Profiles.SAMM_pa.IgnoreMods]\nroads\n\n[Folder.Config]\nProfile = SAMM_pa\n",
    )
    .fixture("write ini");

    materialize_profile_for_run(&game_root, "default").fixture("run");

    let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
        .fixture("the run writes the managed section");
    assert!(ini.contains("[Profiles.SAMM_default.Config]\nParents = Default"), "ini was:\n{ini}");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn a_code_page_ini_still_selects_the_profiles_modloader_profile()
{
    // The run writes its managed section into modloader.ini in the file's
    // own code page. Read back only as UTF-8, a CP1251 ini with a Cyrillic
    // folder name hid that section, and the game was launched on the
    // player's own ModLoader profile, without the run's priorities.
    let game_root = test_root("code_page_launch_profile");
    let folder_loader = game_root.join("modloader");
    fs::create_dir_all(&folder_loader).fixture("create fixture");
    let mut ini: Vec<u8> = b"[Folder.Config]\r\nProfile = Default\r\n\r\n[Profiles.SAMM_default.Priority]\r\n".to_vec();
    // literal: allow: the fixture bytes are a Cyrillic folder name as CP1251 writes it
    ini.extend([0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4]);
    ini.extend(b" = 80\r\n");
    fs::write(folder_loader.join("modloader.ini"), &ini).fixture("write fixture");

    assert_eq!(loader_run_profile(&game_root, "default").as_deref(), Some("SAMM_default"));
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
