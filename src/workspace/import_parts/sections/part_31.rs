
    #[test]
    fn a_readme_ending_in_a_dos_end_of_file_mark_still_imports()
    {
        // Readme instructions are recorded in the generated mod.json. A
        // trailing \x1a reached it unescaped, the JSON was invalid, and the
        // import failed with "generated mod json is invalid" on every retry.
        let root = test_root("readme_control_character");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("DosMod");
        fs::create_dir_all(package.join("CLEO")).fixture("create fixture");
        fs::write(package.join("CLEO").join("x.cs"), b"script").fixture("write fixture");
        fs::write(
            package.join("Readme.txt"),
            b"Copy the CLEO folder to your GTA SA folder.\x1a",
        )
        .fixture("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        import_package_with_options(
            &package,
            &options,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
        .fixture("import");

        assert!(state_directory(&game_root).join("mods").join("dosmod").join("mod.json").is_file());
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
