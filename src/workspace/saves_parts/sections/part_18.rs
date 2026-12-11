
    #[test]
    fn gta_v_saves_are_found_under_profiles()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-v-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = root.join("Profiles").join("abc123");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(profiles.join("SGTA50001"), b"save-one").expect("write fixture");
        fs::write(profiles.join("SGTA50002"), b"save-two").expect("write fixture");
        fs::write(profiles.join("cfg.dat"), b"settings").expect("write fixture");

        let saves = scan_saves_for_adapter(&root, Some(GameAdapterId::GtaV)).expect("scan");
        assert_eq!(saves.len(), SAMPLE_COUNT);
        assert_eq!(saves[0].slot, Some(1));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
