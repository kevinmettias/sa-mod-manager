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
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        return root;
    }
