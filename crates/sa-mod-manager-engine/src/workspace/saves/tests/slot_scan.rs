//! Tests that each game's save slots are found and other files ignored.

use crate::prelude::FixtureValue;
use crate::test_support::recognised_save;
use super::*;

fn scan_for(adapter: &str, root: &Path) -> Vec<SaveFile>
{
    let rules = SaveRules::Package(bundled_saves_spec(adapter));
    return scan_saves_for_rules(root, Some(&rules)).fixture("scan");
}

#[test]
fn scans_save_slots_and_ignores_other_files()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-saves-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    fs::write(root.join("GTASAsf2.b"), b"save")
        .expect("the test fixture is created before this assertion reads it");
    fs::write(root.join("notes.txt"), b"x")
        .expect("the test fixture is created before this assertion reads it");

    let rules = SaveRules::Package(gta_sa_save_spec());
    let saves = scan_saves_for_rules(&root, Some(&rules)).expect("scan the fixture");
    assert_eq!(saves.len(), 1);
    let save = saves.first().expect("one save");
    assert_eq!(save.name, "GTASAsf2.b");
    assert_eq!(save.slot, Some(SAMPLE_SLOT));

    fs::remove_dir_all(&root).expect("remove the test fixture");
}

#[test]
fn saints_row3_remastered_saves_are_found_in_steam_remote()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-sr3-saves-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("sr3save_00.sr3s_pc"), b"one").fixture("write fixture");
    fs::write(root.join("sr3save_01.sr3s_pc"), b"two").fixture("write fixture");
    fs::write(root.join("savedir.sr3d_pc"), b"dir").fixture("write fixture");

    let saves = scan_for(ADAPTER_ROW_3_REMASTERED, &root);
    assert_eq!(saves.len(), SAMPLE_COUNT);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn saints_row3_accepts_both_save_spellings_everywhere()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-sr3-both-saves-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("sr3save_00.sr3s_pc"), b"one").fixture("write fixture");
    fs::write(root.join("sr3save_01.sr3s"), b"two").fixture("write fixture");
    fs::write(root.join("notes.txt"), b"x").fixture("write fixture");

    for adapter in [ADAPTER_ROW_3, ADAPTER_ROW_3_REMASTERED]
    {
        let saves = scan_for(adapter, &root);
        assert_eq!(saves.len(), SAMPLE_COUNT, "{}", adapter);
        let spec = bundled_saves_spec(adapter);
        assert!(recognised_save(&spec, "sr3save_01.sr3s").is_some());
        assert!(recognised_save(&spec, "notes.txt").is_none());
    }
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn package_save_rules_scan_matching_files()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-package-saves-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let nested = root.join("slots");
    fs::create_dir_all(&nested).fixture("create fixture");
    fs::write(root.join("seventh_01.sv7"), b"one").fixture("write fixture");
    fs::write(root.join("Slot07"), b"two").fixture("write fixture");
    fs::write(nested.join("seventh_02.sv7"), b"three").fixture("write fixture");
    fs::write(root.join("notes.txt"), b"x").fixture("write fixture");

    let spec = SaveSpec {
        strategy: Some(crate::game::SaveStrategy::RuleScan),
        strategy_plugin: None,
        documents_folders: Vec::new(),
        variant_documents_folders: Vec::new(),
        local_app_data_folder: None,
        steam_app_id: None,
        suffixes: vec![".sv7".to_string()],
        digit_prefixes: vec!["slot".to_string()],
        digit_prefix_suffixes: Vec::new(),
        snapshot_extra_files: vec!["profile.dat".to_string()],
        snapshot_extra_patterns: Vec::new(),
        snapshot_directories: Vec::new(),
        snapshot_exclude_files: Vec::new(),
        snapshot_exclude_patterns: Vec::new(),
        game_tree_user_data_folders: Vec::new(),
        recursive: true,
    };
    assert!(recognised_save(&spec, "SLOT12").is_some());
    assert!(recognised_save(&spec, "slot.bak").is_none());
    let rules = SaveRules::Package(spec);

    let saves = scan_saves_for_rules(&root, Some(&rules)).fixture("scan");
    assert_eq!(saves.len(), SAMPLE_COUNT + 1);
    assert!(saves
        .iter()
        .find(|save| save.name == "Slot07")
        .is_some_and(|save| save.slot.is_some()));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn saints_row2_bbsave_saves_are_found()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-sr2-saves-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("_100.bbsave"), b"one").fixture("write fixture");
    fs::write(root.join("_101.bbsave"), b"two").fixture("write fixture");
    fs::write(root.join("settings.dat"), b"settings").fixture("write fixture");

    let saves = scan_for(ADAPTER_ROW_2, &root);
    assert_eq!(saves.len(), SAMPLE_COUNT);
    assert!(saves.iter().all(|save| save.slot.is_none()));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn gta_v_saves_are_found_under_profiles()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gta-v-saves-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let profiles = root.join("Profiles").join("abc123");
    fs::create_dir_all(&profiles).fixture("create fixture");
    fs::write(profiles.join("SGTA50001"), b"save-one").fixture("write fixture");
    fs::write(profiles.join("SGTA50002"), b"save-two").fixture("write fixture");
    fs::write(profiles.join("cfg.dat"), b"settings").fixture("write fixture");

    let saves = scan_for(ADAPTER_V, &root);
    assert_eq!(saves.len(), SAMPLE_COUNT);
    assert_eq!(saves.first().fixture("the first save").slot, Some(1));
    fs::remove_dir_all(&root).fixture("remove fixture");
}
