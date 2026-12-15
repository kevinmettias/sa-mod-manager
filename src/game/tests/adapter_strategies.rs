//! Tests that each per-game strategy (placement, content rules, runtime logs, bootstrap, adoption, catalog, saves) answers for every adapter.

use super::*;

/// Fixture values: the adapter tables under judgment are what these name.
pub(super) const IV_LOG_COUNT: usize = 3;

pub(super) const IV_LINE_LIMIT: usize = 30;

pub(super) const V_LOG_COUNT: usize = 2;

pub(super) const SA_LINE_LIMIT: usize = 20;

pub(super) const SR2_CHECK_COUNT: usize = 5;

pub(super) const THIRD_CHECK_INDEX: usize = 2;

pub(super) const LAA_EXECUTABLE_COUNT: usize = 2;

pub(super) const DOCUMENT_FOLDER_COUNT: usize = 2;

#[test]
fn asset_families_are_evidence_scoped_per_adapter()
{
    assert_eq!(GameAdapterId::GtaSa.asset_family("TXD"), Some("texture"));
    assert_eq!(GameAdapterId::GtaSa.asset_family("dff"), Some("model"));
    assert_eq!(GameAdapterId::GtaIv.asset_family("wtd"), Some("texture"));
    assert_eq!(GameAdapterId::GtaIv.asset_family("wdr"), Some("model"));
    assert_eq!(GameAdapterId::GtaV.asset_family("ytd"), Some("texture"));
    assert_eq!(GameAdapterId::GtaV.asset_family("ydr"), Some("model"));
    assert_eq!(GameAdapterId::GtaSa.asset_family("ini"), None);
    assert_eq!(GameAdapterId::SaintsRow2.asset_family("txd"), None);
    assert_eq!(GameAdapterId::SaintsRow3.asset_family("xtbl"), None);
}

#[test]
fn save_and_user_data_file_names_are_adapter_specific()
{
    assert!(GameAdapterId::GtaSa.is_user_data_file_name("GTASAsf2.b"));
    assert!(GameAdapterId::GtaSa.is_user_data_file_name("gta_sa.set"));
    assert!(GameAdapterId::GtaSa.is_user_data_file_name("CINFO.BIN"));
    assert!(GameAdapterId::GtaSa.is_user_data_file_name("stream.ini"));
    assert!(!GameAdapterId::GtaSa.is_user_data_file_name("data/handling.cfg"));
    assert!(GameAdapterId::SaintsRow3.is_user_data_file_name("sr3save_02.sr3s_pc"));
    // Only GTA SA has the extra profile files today.
    assert!(!GameAdapterId::GtaV.is_user_data_file_name("cinfo.bin"));
}

/// The adapter ids the policy surface must answer for.
pub(super) const SAMPLE_ADAPTERS: [GameAdapterId; 6] = [
    GameAdapterId::GtaSa,
    GameAdapterId::GtaIv,
    GameAdapterId::GtaV,
    GameAdapterId::SaintsRow2,
    GameAdapterId::SaintsRow3,
    GameAdapterId::SaintsRow3Remastered,
];

#[test]
fn target_placement_is_an_adapter_strategy()
{
    let root = PathBuf::from("game");
    assert_eq!(
        GameAdapterId::GtaIv.target_root(&TargetKind::Asi, &root, "pkg"),
        root.join("plugins")
    );
    assert_eq!(
        GameAdapterId::GtaIv.target_root(&TargetKind::Scripts, &root, "pkg"),
        root.join("scripts")
    );
    assert_eq!(
        GameAdapterId::GtaV.target_root(&TargetKind::Asi, &root, "pkg"),
        root
    );
    assert_eq!(
        GameAdapterId::GtaV.target_root(&TargetKind::Scripts, &root, "pkg"),
        root.join("scripts")
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.target_root(&TargetKind::Asi, &root, "pkg"),
        root
    );
    assert_eq!(
        GameAdapterId::GtaSa.target_root(&TargetKind::Asi, &root, "pkg"),
        root
    );
    assert_eq!(
        GameAdapterId::GtaSa.target_root(&TargetKind::CleoPlugin, &root, "pkg"),
        root.join("CLEO").join("cleo_plugins")
    );
}

#[test]
fn overlay_recognition_is_an_adapter_strategy()
{
    let root = PathBuf::from("game");
    assert_eq!(
        GameAdapterId::GtaV.overlay_target(&root, "update/update.rpf"),
        Some(root.join("update").join("update.rpf"))
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.overlay_target(&root, "Mods/MyMod/x.xtbl"),
        Some(root.join("Mods").join("MyMod").join("x.xtbl"))
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.overlay_target(&root, "optional_mod_stuff/x.xtbl"),
        None
    );
    assert_eq!(
        GameAdapterId::GtaSa.overlay_target(&root, "update/update.rpf"),
        None
    );
}

#[test]
fn package_content_rules_are_adapter_strategies()
{
    assert!(GameAdapterId::GtaIv.has_scripts_folder());
    assert!(GameAdapterId::GtaV.has_scripts_folder());
    assert!(!GameAdapterId::GtaSa.has_scripts_folder());
    assert!(GameAdapterId::SaintsRow3.is_mods_folder_mod_root());
    assert!(!GameAdapterId::GtaV.is_mods_folder_mod_root());
    assert!(GameAdapterId::GtaV.has_add_on_delivery_support());
    assert!(!GameAdapterId::GtaIv.has_add_on_delivery_support());
    assert!(GameAdapterId::GtaSa.has_sa_runtime_mechanics());
    assert!(!GameAdapterId::SaintsRow2.has_sa_runtime_mechanics());
}

#[test]
fn every_adapter_answers_the_policy_surface()
{
    for adapter in SAMPLE_ADAPTERS
    {
        assert!(!adapter.as_str().is_empty());
        assert!(!adapter.display_name().is_empty());
        assert!(
            !adapter.placement_rules().is_empty(),
            "{} has no placement guidance",
            adapter.as_str()
        );
        let locations = adapter.save_locations();
        assert!(
            !locations.documents_folders.is_empty()
                || locations.steam_app_id.is_some()
                || locations.local_app_data_folder.is_some(),
            "{} declares no save location",
            adapter.as_str()
        );
        adapter.save_snapshot_kind();
        adapter.save_scan_kind();
        adapter.bootstrap_kind();
        adapter.runtime_log_files();
        adapter.variant_folder_tokens();
    }
}

#[test]
fn runtime_logs_are_an_adapter_strategy()
{
    let iv = GameAdapterId::GtaIv.runtime_log_files();
    assert_eq!(iv.len(), IV_LOG_COUNT);
    let iv_first = iv.first().expect("a GTA IV runtime log");
    assert_eq!(iv_first.path, "ScriptHook.log");
    assert_eq!(iv_first.lines, IV_LINE_LIMIT);
    let v = GameAdapterId::GtaV.runtime_log_files();
    assert_eq!(v.len(), V_LOG_COUNT);
    assert_eq!(v.first().expect("a GTA V runtime log").path, "ScriptHookV.log");
    let sa = GameAdapterId::GtaSa.runtime_log_files();
    assert_eq!(sa.first().expect("a San Andreas runtime log").path, "modloader/modloader.log");
    let sa_second = sa.get(1).expect("a second San Andreas runtime log");
    assert_eq!(sa_second.path, "cleo.log");
    assert_eq!(sa_second.lines, SA_LINE_LIMIT);
    assert_eq!(GameAdapterId::SaintsRow2.runtime_log_files(), sa);
}

#[test]
fn bootstrap_is_an_adapter_strategy()
{
    assert_eq!(GameAdapterId::GtaIv.bootstrap_kind(), BootstrapKind::GtaIv);
    assert_eq!(GameAdapterId::GtaV.bootstrap_kind(), BootstrapKind::GtaV);
    assert_eq!(
        GameAdapterId::SaintsRow2.bootstrap_kind(),
        BootstrapKind::SaintsRow
    );
    assert_eq!(GameAdapterId::GtaSa.bootstrap_kind(), BootstrapKind::GtaSa);
    assert_eq!(
        GameAdapterId::SaintsRow2.runtime_executable(),
        Some("SR2_pc.exe")
    );
    assert_eq!(GameAdapterId::GtaV.runtime_executable(), None);
    let sr2 = GameAdapterId::SaintsRow2.runtime_checks();
    assert_eq!(sr2.len(), SR2_CHECK_COUNT);
    let sr2_first = sr2.first().expect("a Saints Row 2 runtime check");
    assert_eq!(sr2_first.id, "juiced");
    assert!(sr2_first.directory);
    assert!(!sr2.get(THIRD_CHECK_INDEX).expect("a third Saints Row 2 runtime check").directory);
    assert!(
        GameAdapterId::SaintsRow3
            .runtime_checks()
            .first()
            .expect("a Saints Row 3 runtime check")
            .required
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.large_address_aware_executables().len(),
        LAA_EXECUTABLE_COUNT
    );
    assert_eq!(
        GameAdapterId::SaintsRow2.large_address_aware_id("SR2_pc.exe"),
        "laa"
    );
    assert_eq!(
        GameAdapterId::SaintsRow3.large_address_aware_id("SaintsRowTheThird_DX11.exe"),
        "laa-saintsrowthethird_dx11"
    );
}

#[test]
fn adoption_is_an_adapter_strategy()
{
    assert_eq!(
        GameAdapterId::GtaIv.adopt_style(),
        AdoptStyle::Loose(&["plugins", "scripts"])
    );
    assert_eq!(
        GameAdapterId::GtaV.adopt_style(),
        AdoptStyle::Loose(&["mods", "scripts", "lml", "plugins"])
    );
    assert_eq!(
        GameAdapterId::SaintsRow2.adopt_style(),
        AdoptStyle::SaintsRow
    );
    assert_eq!(GameAdapterId::GtaSa.adopt_style(), AdoptStyle::ModLoader);
    assert_eq!(
        GameAdapterId::GtaIv.adopt_bootstrap_items().first(),
        Some(&("GTAIV.exe", "GTAIV.exe"))
    );
    assert!(GameAdapterId::GtaSa.adopt_bootstrap_items().is_empty());
    assert!(GameAdapterId::GtaV.has_adopt_identity_roots());
    assert!(GameAdapterId::SaintsRow2.has_adopt_identity_roots());
    // SR3 adopts the same `Mods/<name>` folders as SR2; it has no ModLoader.
    assert!(GameAdapterId::SaintsRow3.has_adopt_identity_roots());
    assert!(GameAdapterId::SaintsRow3Remastered.has_adopt_identity_roots());
    assert!(!GameAdapterId::GtaSa.has_adopt_identity_roots());
    assert!(GameAdapterId::SaintsRow2.is_runtime_patch_folder("JUICED - Patch 1.9"));
    assert!(!GameAdapterId::SaintsRow2.is_runtime_patch_folder("MyMod"));
    assert!(!GameAdapterId::SaintsRow3.is_runtime_patch_folder("JUICED - Patch 1.9"));
}

#[test]
fn catalog_and_patcher_rules_are_adapter_strategies()
{
    assert!(GameAdapterId::GtaSa.has_sa_compatibility_catalog_use());
    assert!(!GameAdapterId::GtaIv.has_sa_compatibility_catalog_use());
    assert!(!GameAdapterId::SaintsRow2.has_sa_compatibility_catalog_use());
    assert!(GameAdapterId::SaintsRow2.has_patcher_requirement());
    assert!(!GameAdapterId::SaintsRow3.has_patcher_requirement());
    assert!(!GameAdapterId::GtaSa.has_patcher_requirement());
}

#[test]
fn unknown_folder_placement_is_an_adapter_strategy()
{
    let root = PathBuf::from("game");
    assert_eq!(
        GameAdapterId::GtaV.unknown_folder_target(&root, "menyooStuff", SourceShape::Folder),
        Some(root.join("menyooStuff"))
    );
    assert_eq!(
        GameAdapterId::GtaIv.unknown_folder_target(&root, "Some Mod/Main", SourceShape::Folder),
        Some(root.join("Some Mod/Main"))
    );
    assert_eq!(
        GameAdapterId::GtaSa.unknown_folder_target(&root, "menyooStuff", SourceShape::Folder),
        None
    );
    assert_eq!(
        GameAdapterId::GtaV.unknown_folder_target(&root, "menyooStuff", SourceShape::File),
        None
    );
    assert_eq!(
        GameAdapterId::GtaV.unknown_folder_target(&root, ".", SourceShape::Folder),
        None
    );
}

#[test]
fn save_locations_and_scans_are_adapter_strategies()
{
    let iv = GameAdapterId::GtaIv.save_locations();
    assert_eq!(iv.documents_folders.len(), DOCUMENT_FOLDER_COUNT);
    assert_eq!(
        iv.documents_folders.get(1).copied(),
        Some(["Rockstar Games", "EFLC"].as_slice())
    );
    assert!(GameAdapterId::GtaIv.is_save_folder_preferring_eflc(Some("eflc")));
    assert!(!GameAdapterId::GtaV.is_save_folder_preferring_eflc(Some("eflc")));
    let sr2 = GameAdapterId::SaintsRow2.save_locations();
    assert_eq!(
        sr2.local_app_data_folder.map(|folder| folder.join("/")),
        Some("THQ/Saints Row 2".to_string())
    );
    assert_eq!(
        GameAdapterId::GtaIv.save_scan_kind(),
        SaveScanKind::Star("sgta4")
    );
    assert_eq!(
        GameAdapterId::GtaV.save_scan_kind(),
        SaveScanKind::Star("sgta5")
    );
    assert_eq!(
        GameAdapterId::SaintsRow3Remastered.save_scan_kind(),
        SaveScanKind::SaintsRow3
    );
    assert_eq!(GameAdapterId::GtaSa.save_scan_kind(), SaveScanKind::Generic);
    assert_eq!(
        GameAdapterId::SaintsRow2.save_snapshot_kind(),
        SaveSnapshotKind::SaintsRow2
    );
    assert_eq!(
        GameAdapterId::SaintsRow3Remastered.save_snapshot_kind(),
        SaveSnapshotKind::SaintsRow3
    );
    assert_eq!(
        GameAdapterId::GtaIv.save_snapshot_kind(),
        SaveSnapshotKind::RockstarProfile
    );
    assert_eq!(
        GameAdapterId::GtaV.save_snapshot_kind(),
        SaveSnapshotKind::RockstarProfile
    );
    assert_eq!(
        GameAdapterId::GtaSa.save_snapshot_kind(),
        SaveSnapshotKind::Generic
    );
}

#[test]
fn sa_vocabulary_rule_is_an_adapter_strategy()
{
    assert!(!GameAdapterId::GtaSa.is_game_directories_below_root_only());
    assert!(!GameAdapterId::SaintsRow2.is_game_directories_below_root_only());
    assert!(GameAdapterId::GtaIv.is_game_directories_below_root_only());
    assert!(GameAdapterId::GtaV.is_game_directories_below_root_only());
}
