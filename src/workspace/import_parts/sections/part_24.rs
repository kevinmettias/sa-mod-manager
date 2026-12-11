
    #[test]
    fn a_settings_variant_mirrors_the_loader_tree_and_applies_last()
    {
        let root = test_root("settings_variant_mirror");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("CLEO").join("Urbanize")).expect("create fixture");
        fs::create_dir_all(
            source
                .join("(settings)")
                .join("2- Medium (default)")
                .join("CLEO")
                .join("Urbanize"),
        )
        .expect("create fixture");
        fs::write(
            source.join("CLEO").join("Urbanize").join("Urbanize.ini"),
            b"base",
        )
        .expect("write fixture");
        fs::write(
            source.join("CLEO").join("Urbanize").join("Urbanize.cs"),
            b"script",
        )
        .expect("write fixture");
        fs::write(
            source
                .join("(settings)")
                .join("2- Medium (default)")
                .join("CLEO")
                .join("Urbanize")
                .join("Urbanize.ini"),
            b"medium",
        )
        .expect("write fixture");
        fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the \"CLEO\" folder to your GTA SA folder.\n",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let mut options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        options
            .includes
            .insert("(settings)/2- Medium (default)".to_string());
        let plan = build_install_plan(&report, &options);
        let base = plan
            .operations
            .iter()
            .position(|operation| operation.source_root == "CLEO")
            .expect("the CLEO tree installs");
        let variant = plan
            .operations
            .iter()
            .position(|operation| {
                operation.source_root.ends_with("/CLEO")
                    && operation.source_root.contains("(settings)")
            })
            .expect("the settings variant installs");
        assert!(
            base < variant,
            "the variant copies after the base so its ini wins: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations[variant]
                .target_root
                .ends_with("CLEO"),
            "the mirrored tree keeps the CLEO target"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
