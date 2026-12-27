//! Tests for the cross-folder asset conflicts `ModLoader` sandbox folders reveal.

use super::super::{is_mergeable_game_resource_file, modloader_conflicts};
use super::{MODLOADER_TEST_HIGH_PRIORITY, MODLOADER_TEST_LOW_PRIORITY, loader_folders};
use crate::capabilities::package_store::RuntimePriorityScale;
use crate::prelude::*;

#[test]
fn modloader_conflicts_detected_across_sandbox_folders_with_priority_winner()
{
    // Two vehicle mods each replace infernus.dff in their own folder — no
    // literal target collision, but a real ModLoader runtime conflict.
    let a = modloader_entry("modloader/ModA/infernus.dff");
    let b = modloader_entry("modloader/ModB/gta3.img/infernus.dff");
    let refs = vec![&a, &b];

    let mut priorities = ModLoaderPriorities {
        default: RuntimePriorityScale::default().default,
        by_folder: BTreeMap::new(),
    };
    priorities
        .by_folder
        .insert("moda".to_string(), MODLOADER_TEST_LOW_PRIORITY);
    priorities
        .by_folder
        .insert("modb".to_string(), MODLOADER_TEST_HIGH_PRIORITY);

    let conflicts = modloader_conflicts(&refs, &priorities, &loader_folders());
    assert_eq!(conflicts.len(), 1);
    let conflict = conflicts.first().expect("the infernus.dff conflict");
    assert_eq!(conflict.asset, "infernus.dff");
    // Higher priority wins.
    assert_eq!(conflict.winner(), "ModB");
    assert!(!conflict.ambiguous);
}

pub(super) fn modloader_entry(target: &str) -> ContentEntry
{
    return ContentEntry {
        target: target.to_string(),
        category: ContentCategory::ModLoader,
        providers: vec!["m".to_string()],
        claims: Vec::new(),
    };
}

#[test]
fn equal_priority_conflict_is_flagged_ambiguous()
{
    let a = modloader_entry("modloader/ModA/player.txd");
    let b = modloader_entry("modloader/ModB/player.txd");
    let refs = vec![&a, &b];
    // Both fall back to the default priority.
    let priorities = ModLoaderPriorities {
        default: RuntimePriorityScale::default().default,
        by_folder: BTreeMap::new(),
    };

    let conflicts = modloader_conflicts(&refs, &priorities, &loader_folders());
    assert_eq!(conflicts.len(), 1);
    assert!(
        conflicts.first().expect("the equal-priority conflict").ambiguous,
        "equal priorities are non-deterministic"
    );
    // A single-folder asset is never a conflict.
    let solo = modloader_entry("modloader/ModA/unique.dff");
    assert!(modloader_conflicts(&[&solo], &priorities, &loader_folders()).is_empty());
}

#[test]
fn mergeable_game_resource_files_are_recognized()
{
    for f in mergeable_game_resource_files_are_recognized_cases()
    {
        assert!(is_mergeable_game_resource_file(f), "{f} should be mergeable");
    }
    // Override-only data, models, and map files are winner-take-all.
    for f in mergeable_game_resource_files_are_recognized_cases_2()
    {
        assert!(!is_mergeable_game_resource_file(f), "{f} should not be mergeable");
    }
}

/// Cases for `mergeable_game_resource_files_are_recognized`, declared apart from the logic that reads them.
pub(super) fn mergeable_game_resource_files_are_recognized_cases() -> Vec<&'static str>
{
    return vec!["modloader/x/data/handling.cfg", "modloader/x/vehicles.ide", "carcols.dat", "weapon.dat",];
}

/// Cases for `mergeable_game_resource_files_are_recognized`, declared apart from the logic that reads them.
pub(super) fn mergeable_game_resource_files_are_recognized_cases_2() -> Vec<&'static str>
{
    return vec!["modloader/x/data/timecyc.dat", "modloader/x/data/maps/la.ipl", "modloader/x/infernus.dff", "readme.txt",];
}

#[test]
fn conflict_marks_merge_against_override()
{
    let priorities = ModLoaderPriorities {
        default: RuntimePriorityScale::default().default,
        by_folder: BTreeMap::new(),
    };
    // Two mods both ship handling.cfg -> mergeable (soft).
    let a = modloader_entry("modloader/ModA/data/handling.cfg");
    let b = modloader_entry("modloader/ModB/data/handling.cfg");
    let merged = modloader_conflicts(&[&a, &b], &priorities, &loader_folders());
    assert_eq!(merged.len(), 1);
    assert!(merged.first().expect("the handling.cfg conflict").mergeable, "handling.cfg is merged by ModLoader");

    // Two mods both ship an .ipl -> override (hard).
    let c = modloader_entry("modloader/ModA/data/maps/city.ipl");
    let d = modloader_entry("modloader/ModB/data/maps/city.ipl");
    let overridden = modloader_conflicts(&[&c, &d], &priorities, &loader_folders());
    assert_eq!(overridden.len(), 1);
    assert!(!overridden.first().expect("the .ipl conflict").mergeable, ".ipl is override-only");
}

#[test]
fn reserved_dot_folders_are_never_treated_as_mods()
{
    let priorities = ModLoaderPriorities::default();
    // A file under modloader/.data must not become a conflicting "mod folder".
    let cached = modloader_entry("modloader/.data/plugins/x.dff");
    let real = modloader_entry("modloader/RealMod/x.dff");
    assert!(modloader_conflicts(&[&cached, &real], &priorities, &loader_folders()).is_empty());
    // And the priority/ignore writer never targets a reserved folder.
    assert_eq!(loader_folders().mod_folder("modloader/.data/x"), None);
    assert_eq!(loader_folders().mod_folder("modloader/.profiles/y"), None);
    assert_eq!(
        loader_folders().mod_folder("modloader/RealMod/x").as_deref(),
        Some("RealMod")
    );
}

#[test]
fn documentation_in_two_modloader_folders_is_not_an_asset_conflict()
{
    // Each mod's readme deployed into its own ModLoader folder was listed
    // as an asset conflict whose "highest priority wins when the game
    // starts". ModLoader never loads a readme, and a file conflict over
    // documentation was already left out.
    let entries = [
        modloader_entry("modloader/ModA/readme.txt"),
        modloader_entry("modloader/ModB/readme.txt"),
        modloader_entry("modloader/ModA/Docs/Manual.pdf"),
        modloader_entry("modloader/ModB/Docs/Manual.pdf"),
        modloader_entry("modloader/ModA/infernus.dff"),
        modloader_entry("modloader/ModB/infernus.dff"),
    ];
    let refs: Vec<&ContentEntry> = entries.iter().collect();
    let priorities = ModLoaderPriorities {
        default: RuntimePriorityScale::default().default,
        by_folder: BTreeMap::new(),
    };

    let conflicts = modloader_conflicts(&refs, &priorities, &loader_folders());

    let assets: Vec<&str> = conflicts.iter().map(|conflict| conflict.asset.as_str()).collect();
    assert_eq!(assets, vec!["infernus.dff"]);
}
