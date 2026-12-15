//! Tests for the viewer models: the CLEO and ASI views and the grouping of entries.

use super::super::{asi_view, cleo_view, group_entries};
use super::EXPECTED_GROUP_ENTRY_COUNT;
use crate::prelude::*;

#[test]
fn cleo_view_pairs_scripts_with_their_companions()
{
    let script = content_entry_fixture("cleo/speedo.cs");
    let ini = content_entry_fixture("cleo/speedo.ini");
    let fxt = content_entry_fixture("cleo/speedo.fxt");
    let orphan = content_entry_fixture("cleo/shared_data.dat");
    let refs = vec![&script, &ini, &fxt, &orphan];

    let view = cleo_view(&refs);
    assert!(view.plugins.is_empty());
    assert_eq!(view.scripts.len(), 1);
    let script_view = view.scripts.first().expect("the speedo.cs script");
    assert_eq!(script_view.script.target, "cleo/speedo.cs");
    let companions: Vec<&str> = script_view
        .companions
        .iter()
        .map(|companion| companion.target.as_str())
        .collect();
    assert_eq!(companions, vec!["cleo/speedo.fxt", "cleo/speedo.ini"]);
    assert_eq!(view.loose.len(), 1);
    assert_eq!(view.loose.first().expect("the orphan data file").target, "cleo/shared_data.dat");
}

#[test]
fn cleo_view_separates_plugins_from_scripts()
{
    let script = content_entry_fixture("cleo/mod.cs");
    let compat = content_entry_fixture("cleo/legacy.cs4");
    let plugin = content_entry_fixture("cleo/cleo_plugins/SA.IniFiles.cleo");
    let refs = vec![&script, &compat, &plugin];

    let view = cleo_view(&refs);
    assert_eq!(view.plugins.len(), 1);
    assert_eq!(view.plugins.first().expect("the CLEO plugin").target, "cleo/cleo_plugins/SA.IniFiles.cleo");
    let scripts: Vec<&str> = view
        .scripts
        .iter()
        .map(|script| script.script.target.as_str())
        .collect();
    assert_eq!(scripts, vec!["cleo/legacy.cs4", "cleo/mod.cs"]);
}

#[test]
fn asi_view_separates_plugins_from_loader_libraries()
{
    let plugin = content_entry_fixture("scripts/CLEO.asi");
    let loader = content_entry_fixture("dinput8.dll");
    let config = content_entry_fixture("scripts/CLEO.ini");
    let refs = vec![&plugin, &loader, &config];

    let view = asi_view(&refs);
    assert_eq!(view.plugins.len(), 1);
    assert_eq!(view.plugins.first().expect("the ASI plugin").target, "scripts/CLEO.asi");
    assert_eq!(view.loaders.len(), 1);
    assert_eq!(view.loaders.first().expect("the loader library").target, "dinput8.dll");
    assert_eq!(view.other.len(), 1);
    assert_eq!(view.other.first().expect("the plugin config").target, "scripts/CLEO.ini");
}

#[test]
fn modloader_entries_group_by_their_sandboxed_folder()
{
    let make = |target: &str| ContentEntry {
        target: target.to_string(),
        category: ContentCategory::ModLoader,
        providers: vec!["m".to_string()],
        claims: Vec::new(),
    };
    let a = make("modloader/ImVehFt/veh.dff");
    let b = make("modloader/ImVehFt/veh.txd");
    let c = make("modloader/HD_Roads/road.txd");
    let refs = vec![&a, &b, &c];

    let groups = group_entries(ContentCategory::ModLoader, &refs);
    let labels: Vec<&str> = groups.iter().map(|(label, _)| label.as_str()).collect();
    assert_eq!(labels, vec!["HD_Roads", "ImVehFt"]);
    let imvehft = groups.iter().find(|(label, _)| label == "ImVehFt").expect("the test fixture is created before this assertion reads it");
    assert_eq!(imvehft.1.len(), EXPECTED_GROUP_ENTRY_COUNT);
}

#[test]
fn non_modloader_entries_group_by_winning_mod()
{
    let entry = ContentEntry {
        target: "data/handling.cfg".to_string(),
        category: ContentCategory::Data,
        providers: vec!["early".to_string(), "late".to_string()],
        claims: Vec::new(),
    };
    let refs = vec![&entry];
    let groups = group_entries(ContentCategory::Data, &refs);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups.first().expect("the winning mod's group").0, "late");
}

pub(super) fn content_entry_fixture(target: &str) -> ContentEntry
{
    return ContentEntry {
        target: target.to_string(),
        category: ContentCategory::Cleo,
        providers: vec!["m".to_string()],
        claims: Vec::new(),
    };
}
