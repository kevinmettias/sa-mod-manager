
    #[test]
    fn listing_ignores_legacy_profile_headers()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-listing-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(profiles.join("a.json"), "{}").expect("write fixture");
        fs::write(profiles.join("a.profile"), "version=1").expect("write fixture");
        fs::write(profiles.join("b.profile"), "version=1").expect("write fixture");

        let (found, legacy) = profile_files(&profiles).expect("list");
        assert_eq!(found.len(), 1);
        assert!(found[0].ends_with("a.json"));
        assert_eq!(legacy, SAMPLE_LEGACY_COUNT, "both legacy headers are counted as ignored");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
