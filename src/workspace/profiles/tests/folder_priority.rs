//! Tests of `ModLoader` folder priority pins: case-insensitive replacement and reaching a folder.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_folder_priority_set_in_another_case_replaces_the_old_one()
{
    // Clearing a folder's priority matched it without case, but setting
    // one stored the name as typed. `mymod` then `MyMod` kept both, and
    // modloader.ini took whichever key sorts last, not the newest value.
    let game_root = test_root("profile_priority_case");
    write_profile_json(
        &game_root,
        &ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        },
    )
    .fixture("write profile");
    // literal: allow: the fixture value is the specimen under judgment
    let earlier = 50;
    // literal: allow: the fixture value is the specimen under judgment
    let newest = 10;
    set_profile_folder_priority(&game_root, "p", "mymod", Some(earlier)).fixture("priority");
    set_profile_folder_priority(&game_root, "p", "MyMod", Some(newest)).fixture("priority again");

    let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
    assert_eq!(overrides.len(), 1, "one folder, one priority: {overrides:?}");
    let rendered = crate::workspace::modloader_priority::write_priority_section(
        crate::workspace::modloader_priority::PrioritySectionWrite {
            existing: "[Profiles.Default.Priority]\n",
            section: "Profiles.Default.Priority",
            // literal: allow: the fixture value is the specimen under judgment
            limit: 100,
            overrides: &overrides,
        },
    );
    assert!(rendered.contains(&format!("MyMod={newest}")), "{rendered}");
    remove_test_profile(&game_root);
}

pub(super) const PINNED: i32 = 90;

#[test]
fn a_priority_pin_must_name_a_folder_of_the_profiles_mods()
{
    // A run applies a ModLoader priority pin only to a folder one of the
    // profile's mods provides. `profile-priority p 100_modhh 90` (a typo)
    // was stored without a word and never applied, so the order the user
    // asked for silently did not happen. It is still kept (a mod providing
    // it may come later), but the caller now learns it reaches nothing.
    let game_root = test_root("profile_priority_folder");
    let config = game_root.join("mods").join("pack").join("mod.json");
    fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
    fs::write(
        &config,
        serde_json::json!({
            "version": 1, "id": "pack", "package": "x", "enabled": true,
            "install_roots": [{"source": ".", "target": "modloader/Pack", "kind": "modloader", "enabled": true, "optional": false}]
        })
        .to_string(),
    )
    .fixture("write mod.json");
    let entry = ProfileModEntry {
        id: "pack".to_string(),
        enabled: true,
        load_order: 0,
        config: config.clone(),
        root_overrides: BTreeMap::new(),
    };
    write_profile_json(&game_root, &ProfileJson { name: "p".to_string(), mods: vec![entry], ..Default::default() })
        .fixture("write profile");

    let typo = set_profile_folder_priority(&game_root, "p", "Pakc", Some(PINNED)).fixture("pin a typo");
    assert_eq!(typo, PinReach::NoFolder(vec!["Pack".to_string()]), "the typo reaches no folder");
    let pinned = set_profile_folder_priority(&game_root, "p", "pack", Some(PINNED)).fixture("pin the folder");
    assert_eq!(pinned, PinReach::Applies, "a folder of the profile's mod");
    set_profile_folder_priority(&game_root, "p", "Pakc", None).fixture("clear the typo");
    let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
    assert_eq!(overrides.values().copied().collect::<Vec<_>>(), vec![PINNED], "{overrides:?}");
    remove_test_profile(&game_root);
}
