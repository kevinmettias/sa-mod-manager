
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

        let saves = scan_saves_for_adapter(&root, Some(GameAdapterId::SaintsRow3Remastered))
            .fixture("scan");
        assert_eq!(saves.len(), SAMPLE_COUNT);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
