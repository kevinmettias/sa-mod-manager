//! Tests for reading and editing the [Folder.Config] section.

use super::super::{modloader_active_profile, modloader_priority_limit, set_folder_config_profile};
use super::{MODLOADER_TEST_LIMIT, MODLOADER_TEST_EXTENDED_LIMIT};

#[test]
fn active_profile_and_limit_read_from_folder_config()
{
    let ini = "\
[Folder.Config]
Profile = SAMP
PriorityLimit = 200
";
    assert_eq!(modloader_active_profile(ini), "SAMP");
    assert_eq!(modloader_priority_limit(ini), MODLOADER_TEST_EXTENDED_LIMIT);
    // Defaults when absent.
    assert_eq!(modloader_active_profile(""), "Default");
    assert_eq!(modloader_priority_limit(""), MODLOADER_TEST_LIMIT);
}

#[test]
fn activate_folder_config_replaces_only_the_profile_line()
{
    let existing = "\
; user notes
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Priority]
ImVehFt = 20
";
    let activated = set_folder_config_profile(existing, "SAMM_save-july-2026");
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
    let activated = set_folder_config_profile("[Profiles.X.Priority]\nA = 1\n", "SAMM_x");
    assert!(activated.contains("[Folder.Config]"));
    assert!(activated.contains("Profile = SAMM_x"));
    assert!(activated.contains("[Profiles.X.Priority]"));
}

#[test]
fn activating_a_profile_joins_an_existing_folder_config_section()
{
    // A `[Folder.Config]` section without a `Profile` line (other settings
    // only) got a second `[Folder.Config]` section appended at the end of
    // modloader.ini for the profile, leaving ModLoader two sections of one
    // name to choose between.
    let ini = "[Folder.Config]
PriorityLimit = 100

[Profiles.Default.Priority]
A = 1
";
    let activated = set_folder_config_profile(ini, "SAMM_p");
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
    assert_eq!(set_folder_config_profile(&activated, "SAMM_p"), activated, "activating again changes nothing");
    // With no such section, one is still added.
    let added = set_folder_config_profile("[Profiles.Default.Priority]
A = 1
", "SAMM_p");
    assert!(added.ends_with("[Folder.Config]
Profile = SAMM_p
"), "{added}");
}
