
#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the adapter tables under judgment are what these name.
    const IV_LOG_COUNT: usize = 3;
    const IV_LINE_LIMIT: usize = 30;
    const V_LOG_COUNT: usize = 2;
    const SA_LINE_LIMIT: usize = 20;
    const SR2_CHECK_COUNT: usize = 5;
    const THIRD_CHECK_INDEX: usize = 2;
    const LAA_EXECUTABLE_COUNT: usize = 2;
    const DOCUMENT_FOLDER_COUNT: usize = 2;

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

    #[test]
    fn saints_row3_lists_alternate_launchers()
    {
        let root = temp_root("sr3-exes");
        fs::write(root.join("SaintsRowTheThird.exe"), b"exe").expect("write fixture");
        fs::write(root.join("SaintsRowTheThird_DX11.exe"), b"exe").expect("write fixture");
        fs::write(root.join("game_launcher.exe"), b"exe").expect("write fixture");
        let install = discover_install_at(&root).expect("SR3 is detected");
        assert_eq!(install.adapter, GameAdapterId::SaintsRow3);
        let executables = &install.variants[0].executables;
        assert!(executables.contains(&"SaintsRowTheThird.exe".to_string()));
        assert!(executables.contains(&"SaintsRowTheThird_DX11.exe".to_string()));
        assert!(executables.contains(&"game_launcher.exe".to_string()));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn every_executable_an_adapter_launches_is_protected_from_mod_copies()
    {
        // A run and a bootstrap install never copy over an executable a game
        // adapter recognises: the list says so, but it was kept by hand and
        // missed Saints Row: The Third's game_launcher.exe, which the adapter
        // launches, so a package carrying one replaced the game's own.
        use crate::prelude::FixtureValue;
        let installs: &[&[&str]] = &[
            &["gta_sa.exe"],
            &["gta-sa.exe"],
            &["GTAIV.exe", "EFLC.exe", "PlayGTAIV.exe"],
            &["GTA5.exe", "PlayGTAV.exe"],
            &["GTA5_Enhanced.exe"],
            &["SR2_pc.exe"],
            &["SaintsRowTheThird.exe", "SaintsRowTheThird_DX11.exe", "game_launcher.exe"],
            &["SRTTR.exe"],
        ];
        let protected = crate::constants::game_executable_names();
        for (index, executables) in installs.iter().enumerate()
        {
            let root = temp_root(&format!("protected-executables-{index}"));
            for name in executables.iter()
            {
                fs::write(root.join(name), b"exe").fixture("write the executable");
            }
            let install = discover_install_at(&root).fixture("the install is detected");
            for executable in install.variants.iter().flat_map(|variant| variant.executables.iter())
            {
                assert!(
                    protected.contains(&executable.to_ascii_lowercase().as_str()),
                    "{executable} ({:?}) is launched by its adapter but not protected",
                    install.adapter
                );
            }
            fs::remove_dir_all(&root).fixture("remove fixture");
        }
    }

    #[test]
    fn detects_gta_v_legacy_and_enhanced_variants()
    {
        let root = temp_root("gta-v");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        fs::write(root.join("PlayGTAV.exe"), b"exe").expect("write fixture");
        let install = discover_install_at(&root).expect("GTA V is detected");
        assert_eq!(install.adapter, GameAdapterId::GtaV);
        let legacy = install
            .variants
            .iter()
            .find(|variant| variant.id == "gtav-legacy")
            .expect("legacy variant");
        assert!(legacy.executables.contains(&"GTA5.exe".to_string()));
        assert!(legacy.executables.contains(&"PlayGTAV.exe".to_string()));

        fs::write(root.join("GTA5_Enhanced.exe"), b"exe").expect("write fixture");
        let install = discover_install_at(&root).expect("GTA V Enhanced is detected");
        assert!(install
            .variants
            .iter()
            .any(|variant| variant.id == "gtav-enhanced"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    /// The adapter ids the policy surface must answer for.
    const SAMPLE_ADAPTERS: [GameAdapterId; 6] = [
        GameAdapterId::GtaSa,
        GameAdapterId::GtaIv,
        GameAdapterId::GtaV,
        GameAdapterId::SaintsRow2,
        GameAdapterId::SaintsRow3,
        GameAdapterId::SaintsRow3Remastered,
    ];

    #[test]
    fn a_game_folder_typed_with_a_trailing_backslash_inside_quotes_is_found()
    {
        // `--game "F:\Games\GTA San Andreas\"` reaches the program as
        // `F:\Games\GTA San Andreas"`: on Windows the backslash before the
        // closing quote escapes it. The folder was then not an install, and
        // with arguments after it the open quote swallowed them as well.
        let root = temp_root("quoted_game_root");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let typed = root.display().to_string();
        for argument in quoted_game_folder_arguments(&typed)
        {
            assert_eq!(install_root_for(Path::new(&argument)), root, "{argument}");
        }
        assert_eq!(install_root_for(&root), root, "a plain folder is unchanged");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

/// The quote character the fixture types around a game folder.
const CLOSING_QUOTE: char = '"';
/// How many argument spellings the fixture tries.
const GAME_FOLDER_ARGUMENT_COUNT: usize = 2;

/// The two ways the fixture types a game folder with a trailing backslash.
fn quoted_game_folder_arguments(typed: &str) -> [String; GAME_FOLDER_ARGUMENT_COUNT]
{
    return [
        format!("{typed}{CLOSING_QUOTE}"),
        format!("{typed}{CLOSING_QUOTE} --profile racing"),
    ];
}

    #[test]
    fn a_relative_game_folder_is_resolved_against_the_working_folder_once()
    {
        // `--game .` was kept relative, so every path the manager recorded from
        // it named other files once read from another working folder.
        let here = env::current_dir().expect("the working folder");
        assert_eq!(install_root_for(Path::new(".")), here);
        let typed = Path::new("relative-game-folder");
        let resolved = install_root_for(typed);
        assert!(resolved.is_absolute(), "{}", resolved.display());
        assert_eq!(resolved, here.join(typed));
    }

    #[test]
    fn detects_sa_iv_ce_and_saints_row_fixtures()
    {
        let root = temp_root("detect");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let sa = discover_install_at(&root).expect("SA is detected");
        assert_eq!(sa.adapter, GameAdapterId::GtaSa);
        assert_eq!(sa.variants[0].id, "sa-1.0"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

        let iv_root = root.join("Grand Theft Auto IV");
        fs::create_dir_all(iv_root.join("GTAIV").join("update")).expect("create fixture");
        fs::create_dir_all(iv_root.join("GTAIV").join("TLAD")).expect("create fixture");
        fs::write(iv_root.join("GTAIV").join("GTAIV.exe"), b"exe").expect("write fixture");
        fs::write(iv_root.join("GTAIV").join("PlayGTAIV.exe"), b"exe").expect("write fixture");
        fs::write(
            iv_root.join("GTAIV").join("update").join("update.txt"),
            "Grand Theft Auto IV: The Complete Edition with Fusion Fix",
        )
        .expect("write fixture");
        let iv = discover_install_at(&iv_root).expect("GTA IV is detected");
        assert_eq!(iv.adapter, GameAdapterId::GtaIv);
        assert_eq!(iv.variants[0].id, "iv-ce");
        assert_eq!(iv.variants[0].episodes, vec!["The Lost and Damned".to_string()]);

        let sr_root = temp_root("sr2");
        fs::write(sr_root.join("SR2_pc.exe"), b"exe").expect("write fixture");
        let sr = discover_install_at(&sr_root).expect("SR2 is detected");
        assert_eq!(sr.adapter, GameAdapterId::SaintsRow2);

        fs::remove_dir_all(&root).expect("remove fixture");
        fs::remove_dir_all(&sr_root).expect("remove fixture");
    }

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
        assert_eq!(iv[0].path, "ScriptHook.log");
        assert_eq!(iv[0].lines, IV_LINE_LIMIT);
        let v = GameAdapterId::GtaV.runtime_log_files();
        assert_eq!(v.len(), V_LOG_COUNT);
        assert_eq!(v[0].path, "ScriptHookV.log");
        let sa = GameAdapterId::GtaSa.runtime_log_files();
        assert_eq!(sa[0].path, "modloader/modloader.log");
        assert_eq!(sa[1].path, "cleo.log");
        assert_eq!(sa[1].lines, SA_LINE_LIMIT);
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
        assert_eq!(sr2[0].id, "juiced");
        assert!(sr2[0].directory);
        assert!(!sr2[THIRD_CHECK_INDEX].directory);
        assert!(GameAdapterId::SaintsRow3.runtime_checks()[0].required);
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
            GameAdapterId::GtaIv.adopt_bootstrap_items()[0],
            ("GTAIV.exe", "GTAIV.exe")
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
            iv.documents_folders[1],
            ["Rockstar Games", "EFLC"].as_slice()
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

    fn temp_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-game-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        return root;
    }

}
