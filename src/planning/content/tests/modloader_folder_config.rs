//! Tests for reading and editing the [Folder.Config] section.

use super::{MODLOADER_TEST_LIMIT, MODLOADER_TEST_EXTENDED_LIMIT};
use crate::test_support::LoaderGame;

#[test]
fn active_profile_and_limit_read_from_folder_config()
{
    let game = LoaderGame::installed("active_profile_and_limit_read_from_folde");
    let ini = "\
[Folder.Config]
Profile = SAMP
PriorityLimit = 200
";
    assert_eq!(game.profiles().active(ini), "SAMP");
    assert_eq!(game.rules.priority_limit(ini), MODLOADER_TEST_EXTENDED_LIMIT);
    // Defaults when absent.
    assert_eq!(game.profiles().active(""), "Default");
    assert_eq!(game.rules.priority_limit(""), MODLOADER_TEST_LIMIT);
}

#[test]
fn activate_folder_config_replaces_only_the_profile_line()
{
    let game = LoaderGame::installed("activate_folder_config_replaces_only_the");
    let existing = "\
; user notes
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Priority]
ImVehFt = 20
";
    let activated = game.profiles().activate(existing, "SAMM_save-july-2026");
    assert!(activated.contains("Profile = SAMM_save-july-2026"));
    assert!(!activated.contains("Profile = Default"));
    assert!(activated.contains("; user notes"));
    assert!(activated.contains("PriorityLimit = 100"));
    assert!(activated.contains("[Profiles.Default.Priority]"));
    assert!(activated.contains("ImVehFt = 20"));
}

#[test]
fn activate_folder_config_adds_the_section_when_absent()
{
    let game = LoaderGame::installed("activate_folder_config_adds_the_section_");
    let activated = game.profiles().activate("[Profiles.X.Priority]\nA = 1\n", "SAMM_x");
    assert!(activated.contains("[Folder.Config]"));
    assert!(activated.contains("Profile = SAMM_x"));
    assert!(activated.contains("[Profiles.X.Priority]"));
}

#[test]
fn activating_a_profile_joins_an_existing_folder_config_section()
{
    let game = LoaderGame::installed("activating_a_profile_joins_an_existing_f");
    // A `[Folder.Config]` section without a `Profile` line (other settings
    // only) got a second `[Folder.Config]` section appended at the end of
    // modloader.ini for the profile, leaving ModLoader two sections of one
    // name to choose between.
    let ini = "[Folder.Config]
PriorityLimit = 100

[Profiles.Default.Priority]
A = 1
";
    let activated = game.profiles().activate(ini, "SAMM_p");
    assert_eq!(activated.matches("[Folder.Config]").count(), 1, "{activated}");
    assert_eq!(
        activated,
        "[Folder.Config]
PriorityLimit = 100
Profile = SAMM_p

[Profiles.Default.Priority]
A = 1
"
    );
    assert_eq!(game.profiles().activate(&activated, "SAMM_p"), activated, "activating again changes nothing");
    // With no such section, one is still added.
    let added = game.profiles().activate("[Profiles.Default.Priority]
A = 1
", "SAMM_p");
    assert!(added.ends_with("[Folder.Config]
Profile = SAMM_p
"), "{added}");
}
