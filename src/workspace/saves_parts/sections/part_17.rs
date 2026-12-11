
    #[test]
    fn saints_row2_bbsave_saves_are_found()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr2-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("_100.bbsave"), b"one").expect("write fixture");
        fs::write(root.join("_101.bbsave"), b"two").expect("write fixture");
        fs::write(root.join("settings.dat"), b"settings").expect("write fixture");

        let saves = scan_saves_for_adapter(&root, Some(GameAdapterId::SaintsRow2))
            .expect("scan");
        assert_eq!(saves.len(), SAMPLE_COUNT);
        assert!(saves.iter().all(|save| save.slot.is_none()));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
