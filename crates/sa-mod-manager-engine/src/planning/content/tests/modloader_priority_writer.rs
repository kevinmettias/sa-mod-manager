//! Tests for spreading priorities and rendering them into modloader.ini.

use super::super::spread_priority;
use super::{MODLOADER_PRIORITY_PAIR_COUNT, MODLOADER_PRIORITY_TRIPLE_COUNT, MODLOADER_TEST_LIMIT, MODLOADER_TEST_MID_PRIORITY};
use crate::prelude::*;
use crate::test_support::LoaderGame;

/// Fixture values: the priority spread under judgment is what these name.
pub(super) const SAMPLE_PRIORITY_02: i32 = 100;

pub(super) const SAMPLE_SPREAD_START: usize = 2;

#[test]
fn spread_priority_is_ordered_distinct_and_centered()
{
    let game = LoaderGame::installed("spread_priority_is_ordered_distinct_and_");
    // Two mods land at the extremes; three straddle the default.
    assert_eq!(
        spread_priority(0, MODLOADER_PRIORITY_PAIR_COUNT, MODLOADER_TEST_LIMIT),
        1
    );
    assert_eq!(
        spread_priority(1, MODLOADER_PRIORITY_PAIR_COUNT, MODLOADER_TEST_LIMIT),
        SAMPLE_PRIORITY_02
    );
    assert_eq!(
        spread_priority(0, MODLOADER_PRIORITY_TRIPLE_COUNT, MODLOADER_TEST_LIMIT),
        1
    );
    assert_eq!(
        spread_priority(1, MODLOADER_PRIORITY_TRIPLE_COUNT, MODLOADER_TEST_LIMIT),
        MODLOADER_TEST_MID_PRIORITY
    );
    assert_eq!(
        spread_priority(SAMPLE_SPREAD_START, MODLOADER_PRIORITY_TRIPLE_COUNT, MODLOADER_TEST_LIMIT),
        SAMPLE_PRIORITY_02
    );
    // A lone mod sits near the default.
    assert_eq!(
        spread_priority(0, 1, MODLOADER_TEST_LIMIT),
        game.rules.scale().default
    );
}

#[test]
fn render_priority_ini_from_scratch_sets_profile_and_section()
{
    let game = LoaderGame::installed("render_priority_ini_from_scratch_sets_pr");
    let mut priorities = BTreeMap::new();
    priorities.insert("HD_Roads".to_string(), 1);
    priorities.insert("ImVehFt".to_string(), MODLOADER_TEST_LIMIT);
    let ini = game.rules.render_priority_ini(None, "Default", MODLOADER_TEST_LIMIT, &priorities)
        .expect("the test fixture is created before this assertion reads it");

    assert!(ini.contains("[Folder.Config]"));
    assert!(ini.contains("Profile = Default"));
    assert!(ini.contains("[Profiles.Default.Priority]"));
    assert!(ini.contains("HD_Roads = 1"));
    assert!(ini.contains("ImVehFt = 100"));
    // Round-trips through our own reader.
    let parsed = game.rules.parse_priorities(&ini);
    assert_eq!(parsed.for_folder("ImVehFt"), MODLOADER_TEST_LIMIT);
    assert_eq!(parsed.for_folder("HD_Roads"), 1);
}

#[test]
fn render_priority_ini_preserves_unrelated_lines_and_updates_in_place()
{
    let game = LoaderGame::installed("render_priority_ini_preserves_unrelated_");
    let existing = "\
; user notes
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Config]
IgnoreAllMods = false

[Profiles.Default.Priority]
ImVehFt = 20
UserMod = 90

[Profiles.Default.IgnoreMods]
_ignore
";
    let mut priorities = BTreeMap::new();
    // Update an existing managed folder and add a new one; UserMod untouched.
    priorities.insert("ImVehFt".to_string(), MODLOADER_TEST_LIMIT);
    priorities.insert("HD_Roads".to_string(), 1);
    let ini = game.rules.render_priority_ini(
        Some(existing),
        "Default",
        MODLOADER_TEST_LIMIT,
        &priorities,
    )
    .expect("the test fixture is created before this assertion reads it");

    assert!(ini.contains("; user notes"));
    assert!(ini.contains("[Profiles.Default.Config]"));
    assert!(ini.contains("UserMod = 90"), "unmanaged folder preserved");
    assert!(
        ini.contains("ImVehFt = 100"),
        "managed folder updated in place"
    );
    assert!(ini.contains("HD_Roads = 1"), "new managed folder added");
    assert!(ini.contains("[Profiles.Default.IgnoreMods]"));
    assert!(ini.contains("_ignore"));
    // The new folder is inserted inside the Priority section, before the
    // next section header.
    let priority_idx = ini.find("[Profiles.Default.Priority]").expect("the test fixture is created before this assertion reads it");
    let ignore_idx = ini.find("[Profiles.Default.IgnoreMods]").expect("the test fixture is created before this assertion reads it");
    let hd_idx = ini.find("HD_Roads = 1").expect("the test fixture is created before this assertion reads it");
    assert!(priority_idx < hd_idx && hd_idx < ignore_idx);
}

#[test]
fn render_priority_ini_returns_none_when_already_current()
{
    let game = LoaderGame::installed("render_priority_ini_returns_none_when_al");
    let existing = "\
[Folder.Config]
Profile = Default

[Profiles.Default.Priority]
ImVehFt = 100
";
    let mut priorities = BTreeMap::new();
    priorities.insert("ImVehFt".to_string(), MODLOADER_TEST_LIMIT);
    assert!(
        game.rules.render_priority_ini(
            Some(existing),
            "Default",
            MODLOADER_TEST_LIMIT,
            &priorities
        )
        .is_none(),
        "no change should skip the write"
    );
}
