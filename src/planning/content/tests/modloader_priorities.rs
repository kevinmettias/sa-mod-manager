//! Tests for reading `ModLoader` folder priorities for a profile and its parents.

use super::super::{MODLOADER_BUILTIN_DEFAULT_PRIORITY, parse_modloader_priorities, parse_modloader_priorities_for};
use super::{MODLOADER_TEST_DEFAULT_PRIORITY, MODLOADER_TEST_LIMIT, MODLOADER_TEST_LOW_PRIORITY};

pub(super) const SAMPLE_PRIORITY: i32 = 10;

pub(super) const SAMPLE_OVERRIDE_PRIORITY: i32 = 80;

pub(super) const SAMPLE_PARENT_PRIORITY: i32 = 90;

#[test]
fn modloader_priorities_parse_section_and_default()
{
    let ini = "\
[Config]
DefaultPriority = 60

[Config.Priority]
; comment line
ImVehFt = 100
HD_Roads=30   ; inline comment
";
    let priorities = parse_modloader_priorities(ini);
    assert_eq!(priorities.default, MODLOADER_TEST_DEFAULT_PRIORITY);
    assert_eq!(priorities.for_folder("ImVehFt"), MODLOADER_TEST_LIMIT);
    // Case-insensitive folder lookup.
    assert_eq!(
        priorities.for_folder("hd_roads"),
        MODLOADER_TEST_LOW_PRIORITY
    );
    // Unknown folder falls back to the default.
    assert_eq!(
        priorities.for_folder("SomethingElse"),
        MODLOADER_TEST_DEFAULT_PRIORITY
    );
}

#[test]
fn modloader_priorities_follow_one_profile_and_its_parents()
{
    // Every manager profile leaves its own `SAMM_<profile>` section. All
    // priority sections were merged, so the last one in the file decided
    // every folder for every profile, and for the game's active profile.
    let ini = "\
[Folder.Config]
Profile = Default

[Profiles.Default.Priority]
Alpha = 10

[Profiles.SAMM_a.Config]
Parents = Default

[Profiles.SAMM_a.Priority]
Beta = 80

[Profiles.SAMM_b.Config]
Parents = Default

[Profiles.SAMM_b.Priority]
Alpha = 90
Beta = 5
";
    let active = parse_modloader_priorities(ini);
    assert_eq!(active.for_folder("alpha"), SAMPLE_PRIORITY);
    assert_eq!(active.for_folder("beta"), MODLOADER_BUILTIN_DEFAULT_PRIORITY);

    let managed = parse_modloader_priorities_for(ini, "SAMM_a");
    assert_eq!(managed.for_folder("alpha"), SAMPLE_PRIORITY, "inherited from Default");
    assert_eq!(managed.for_folder("beta"), SAMPLE_OVERRIDE_PRIORITY);
    let other = parse_modloader_priorities_for(ini, "SAMM_b");
    assert_eq!(other.for_folder("alpha"), SAMPLE_PARENT_PRIORITY, "the profile overrides its parent");
}
