    #[test]
    fn a_bundle_from_another_game_is_refused()
    {
        // A bundle did not say which game it came from. A San Andreas
        // profile imported into a GTA V folder without a word, its mods'
        // modloader/ and CLEO targets bound for a game that reads neither.
        let root = bundle_root("other-game");
        let san_andreas = root.join("sa");
        let gta_v = root.join("gtav");
        fs::create_dir_all(&san_andreas).fixture("create sa");
        fs::create_dir_all(&gta_v).fixture("create gta v");
        fs::write(san_andreas.join("gta_sa.exe"), b"exe").fixture("write sa exe");
        fs::write(gta_v.join("GTA5.exe"), b"exe").fixture("write gta v exe");
        write_empty_profile(&san_andreas, "cars");
        let export = export_profile_bundle(&san_andreas, "cars", None).fixture("export");
        let request = |game_root| BundleImportRequest {
            game_root,
            bundle_path: Path::new(&export.path),
            name_override: None,
            force: false,
            activate: false,
        };

        let refused = import_profile_bundle(request(&gta_v));

        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("GTA San Andreas"), "the refusal names the bundle's game: {message}");
        assert!(!state_directory(&gta_v).join("profiles").join("cars.json").exists());
        let same_game = BundleImportRequest { name_override: Some("cars-copy"), ..request(&san_andreas) };
        import_profile_bundle(same_game).fixture("the same game imports it");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
