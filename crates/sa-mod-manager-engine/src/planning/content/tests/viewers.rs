//! Tests for how the shipped viewers sort and group a category's entries.

use super::super::{SectionRows, group_entries, viewer_sections};
use super::{EXPECTED_GROUP_ENTRY_COUNT, loader_folders};
use crate::model::ViewerGrouping;
use crate::prelude::*;

fn targets<'a>(section: &SectionRows<'a>) -> Vec<&'a str>
{
    return section.rows.iter().map(|row| return row.entry.target.as_str()).collect();
}

#[test]
fn the_script_viewer_pairs_scripts_with_their_companions()
{
    let script = content_entry_fixture("cleo/speedo.cs");
    let ini = content_entry_fixture("cleo/speedo.ini");
    let fxt = content_entry_fixture("cleo/speedo.fxt");
    let orphan = content_entry_fixture("cleo/shared_data.dat");
    let refs = vec![&script, &ini, &fxt, &orphan];

    let viewer = ContentCategory::Cleo.viewer();
    let sections = viewer_sections(&viewer, &refs);
    let [plugins, scripts, loose] = sections.as_slice() else {
        panic!("the script viewer has three sections: {}", sections.len());
    };
    assert!(plugins.rows.is_empty());
    assert_eq!(targets(scripts), vec!["cleo/speedo.cs"]);
    let companions: Vec<&str> = scripts
        .rows
        .first()
        .expect("the speedo.cs script")
        .companions
        .iter()
        .map(|companion| companion.target.as_str())
        .collect();
    assert_eq!(companions, vec!["cleo/speedo.fxt", "cleo/speedo.ini"]);
    assert_eq!(targets(loose), vec!["cleo/shared_data.dat"]);
}

#[test]
fn the_script_viewer_separates_plugins_from_scripts()
{
    let script = content_entry_fixture("cleo/mod.cs");
    let compat = content_entry_fixture("cleo/legacy.cs4");
    let plugin = content_entry_fixture("cleo/cleo_plugins/SA.IniFiles.cleo");
    let refs = vec![&script, &compat, &plugin];

    let viewer = ContentCategory::Cleo.viewer();
    let sections = viewer_sections(&viewer, &refs);
    let [plugins, scripts, loose] = sections.as_slice() else {
        panic!("the script viewer has three sections: {}", sections.len());
    };
    assert_eq!(targets(plugins), vec!["cleo/cleo_plugins/SA.IniFiles.cleo"]);
    assert_eq!(targets(scripts), vec!["cleo/legacy.cs4", "cleo/mod.cs"]);
    assert!(loose.rows.is_empty());
}

#[test]
fn the_plugin_viewer_separates_plugins_from_loader_libraries()
{
    let plugin = content_entry_fixture("scripts/CLEO.asi");
    let loader = content_entry_fixture("dinput8.dll");
    let config = content_entry_fixture("scripts/CLEO.ini");
    let refs = vec![&plugin, &loader, &config];

    let viewer = ContentCategory::Asi.viewer();
    let sections = viewer_sections(&viewer, &refs);
    let [plugins, loaders, other] = sections.as_slice() else {
        panic!("the plugin viewer has three sections: {}", sections.len());
    };
    assert_eq!(targets(plugins), vec!["scripts/CLEO.asi"]);
    assert_eq!(targets(loaders), vec!["dinput8.dll"]);
    assert_eq!(targets(other), vec!["scripts/CLEO.ini"]);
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

    let viewer = ContentCategory::ModLoader.viewer();
    assert_eq!(viewer.group_by, ViewerGrouping::RuntimeFolder);
    let groups = group_entries(viewer.group_by, &refs, &loader_folders());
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
    let groups = group_entries(ContentCategory::Data.viewer().group_by, &refs, &loader_folders());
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
