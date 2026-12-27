//! Tests of ignore, skip and winner patterns matching every spelling a run reads.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn ignore_files_and_priority_overrides_round_trip()
{
    let game_root = test_root("profile_ignore");
    write_profile_json(
        &game_root,
        &ProfileJson {
            name: "p".to_string(),
            mods: vec![ProfileModEntry {
                id: "winner".to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER,
                config: game_root.join("mods").join("winner").join("mod.json"),
                root_overrides: BTreeMap::new(),
            }],
            ..Default::default()
        },
    )
    .fixture("write profile");

    set_profile_ignore_file(&game_root, "p", "weapon.dat", ProfileModActivation::Enabled).fixture("ignore");
    let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
    assert!(profile
        .extra
        .get("ignore_files")
        .and_then(serde_json::Value::as_array)
        .map(|items| items.iter().any(|value| value.as_str() == Some("weapon.dat")))
        .unwrap_or(false));

    set_profile_ignore_file(&game_root, "p", "WEAPON.DAT", ProfileModActivation::Disabled).fixture("unignore");
    let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
    assert!(!profile.extra.contains_key("ignore_files"));

    set_profile_skip_file(&game_root, "p", "*.cs", ProfileModActivation::Enabled).fixture("skip");
    let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
    assert_eq!(
        profile
            .extra
            .get("skip_files")
            .and_then(serde_json::Value::as_array)
            .map(Vec::len),
        Some(1)
    );
    set_profile_skip_file(&game_root, "p", "*.cs", ProfileModActivation::Disabled).fixture("unskip");
    assert!(!load_profile_for_edit(&game_root, "p")
        .fixture("read profile")
        .extra
        .contains_key("skip_files"));

    set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("winner")).fixture("winner");
    let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
    assert_eq!(
        profile
            .extra
            .get("winners")
            .and_then(|value| value.get("CLEO/shared.cs"))
            .and_then(serde_json::Value::as_str),
        Some("winner")
    );
    // A winner naming a mod outside the profile would suppress every copy of
    // the destination and never materialize one, so it is rejected outright.
    assert!(set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("missing")).is_err());
    assert!(set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("  ")).is_err());
    set_profile_winner(&game_root, "p", "CLEO/shared.cs", None).fixture("clear winner");
    assert!(!load_profile_for_edit(&game_root, "p")
        .fixture("read profile")
        .extra
        .contains_key("winners"));

    set_profile_folder_priority(&game_root, "p", "Proper Fixes", Some(SAMPLE_PRIORITY)).fixture("priority");
    let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
    assert_eq!(overrides.get("Proper Fixes"), Some(&SAMPLE_PRIORITY));
    set_profile_folder_priority(&game_root, "p", "proper fixes", None).fixture("clear");
    assert!(read_modloader_overrides(&state_directory(&game_root), "p").is_empty());
    remove_test_profile(&game_root);
}

#[test]
fn choosing_a_new_winner_for_a_file_replaces_the_old_one()
{
    // Winner patterns match without regard to case or separator, but a
    // new choice was stored beside the old one when spelled differently.
    // Two claims naming different mods suppress each other, so the file
    // stopped being deployed at all. A winner typed with a stray space
    // was also stored with it and then matched no mod.
    let game_root = test_root("profile_winner_replace");
    let entry = |id: &str| ProfileModEntry {
        id: id.to_string(),
        enabled: true,
        load_order: SAMPLE_LOAD_ORDER,
        config: game_root.join("mods").join(id).join("mod.json"),
        root_overrides: BTreeMap::new(),
    };
    write_profile_json(
        &game_root,
        &ProfileJson {
            name: "p".to_string(),
            mods: vec![entry("a"), entry("b")],
            ..Default::default()
        },
    )
    .expect("write profile");

    set_profile_winner(&game_root, "p", "CLEO/Shared.cs", Some("a"))
        .fixture("first winner");
    set_profile_winner(&game_root, "p", "cleo\\shared.cs", Some(" b "))
        .fixture("new winner");

    let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
    let winners = profile
        .extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
        .cloned()
        .unwrap_or_default();
    assert_eq!(winners.len(), 1, "one claim for the file: {winners:?}");
    assert_eq!(winners.values().next().and_then(serde_json::Value::as_str), Some("b"));

    // Skip patterns match the same way: un-skipping a file spelled with
    // the other separator left it skipped while the command succeeded.
    set_profile_skip_file(
        &game_root,
        "p",
        "data\\Shared.dat",
        ProfileModActivation::Enabled,
    )
    .fixture("skip");
    set_profile_skip_file(
        &game_root,
        "p",
        "DATA/shared.dat",
        ProfileModActivation::Disabled,
    )
    .fixture("unskip");
    assert!(
        !load_profile_for_edit(&game_root, "p")
            .expect("read profile")
            .extra
            .contains_key("skip_files"),
        "the file is no longer skipped"
    );
    remove_test_profile(&game_root);
}

pub(super) const FILES_CLAIMED: usize = 2;

#[test]
fn a_winner_or_skip_respelled_as_a_run_reads_it_replaces_the_old_one()
{
    // A run reads `./data/x.cfg` as `data/x.cfg` and folds case beyond
    // ASCII. Setting a winner compared spellings ASCII-only and kept the
    // `./`, so a new choice for `машина.dff` after one for `МАШИНА.dff`
    // was stored beside it: the two claims named different mods,
    // suppressed each other, and the file was deployed by neither.
    let game_root = test_root("profile_winner_respelled");
    // One claim for the model and one for the config.
    let entry = |id: &str| ProfileModEntry {
        id: id.to_string(),
        enabled: true,
        load_order: SAMPLE_LOAD_ORDER,
        config: game_root.join("mods").join(id).join("mod.json"),
        root_overrides: BTreeMap::new(),
    };
    write_profile_json(
        &game_root,
        &ProfileJson {
            name: "p".to_string(),
            mods: vec![entry("a"), entry("b")],
            ..Default::default()
        },
    )
    .fixture("write profile");
    let winners = || {
        return load_profile_for_edit(&game_root, "p")
            .fixture("read profile")
            .extra
            .get("winners")
            .and_then(serde_json::Value::as_object)
            .cloned()
            .unwrap_or_default();
    };

    set_profile_winner(&game_root, "p", "models/МАШИНА.dff", Some("a")).fixture("first winner");
    set_profile_winner(&game_root, "p", "models/машина.dff", Some("b")).fixture("new winner");
    assert_eq!(winners().len(), 1, "one claim for the file: {:?}", winners());
    set_profile_winner(&game_root, "p", "./data/x.cfg", Some("a")).fixture("first winner");
    set_profile_winner(&game_root, "p", "data/x.cfg", Some("b")).fixture("new winner");
    assert_eq!(winners().len(), FILES_CLAIMED, "one claim for each file: {:?}", winners());

    set_profile_skip_file(&game_root, "p", "./ДАННЫЕ/x.dat", ProfileModActivation::Enabled).fixture("skip");
    set_profile_skip_file(&game_root, "p", "данные/x.dat", ProfileModActivation::Disabled).fixture("unskip");
    assert!(
        !load_profile_for_edit(&game_root, "p").fixture("read profile").extra.contains_key("skip_files"),
        "the file is no longer skipped"
    );
    remove_test_profile(&game_root);
}

#[test]
fn unignoring_a_file_removes_every_spelling_of_it()
{
    // ModLoader reads `data\\x.cfg` and `data/x.cfg` as one pattern, and
    // un-skipping already removes every spelling of a skip. Un-ignoring
    // compared the text as typed and removed one match: under the other
    // separator, or with a second spelling in the list, the file stayed
    // ignored while the command reported success.
    let game_root = test_root("profile_unignore_spellings");
    write_profile_json(&game_root, &ProfileJson { name: "p".to_string(), ..Default::default() })
        .fixture("write profile");
    let ignored = || {
        return load_profile_for_edit(&game_root, "p")
            .fixture("read profile")
            .extra
            .get("ignore_files")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
    };
    set_profile_ignore_file(&game_root, "p", "data/handling.cfg", ProfileModActivation::Enabled).fixture("ignore");
    set_profile_ignore_file(&game_root, "p", "DATA\\handling.cfg", ProfileModActivation::Enabled)
        .fixture("ignore again under another spelling");
    assert_eq!(ignored().len(), 1, "one pattern for one file: {:?}", ignored());
    let mut profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
    if let Some(items) = profile.extra.get_mut("ignore_files").and_then(serde_json::Value::as_array_mut)
    {
        items.push(serde_json::Value::String("Data/Handling.cfg".to_string()));
    }
    write_profile_json(&game_root, &profile).fixture("a second spelling added by hand");

    set_profile_ignore_file(&game_root, "p", "data\\handling.cfg", ProfileModActivation::Disabled).fixture("unignore");

    assert!(ignored().is_empty(), "the file is no longer ignored: {:?}", ignored());
    remove_test_profile(&game_root);
}
