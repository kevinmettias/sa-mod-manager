
    #[test]
    fn selecting_a_language_does_not_select_nested_settings_variants()
    {
        let root = test_root("nested_settings_options");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("EN").join("PedSkills")).expect("create fixture");
        fs::create_dir_all(source.join("EN").join("(settings)").join("hard"))
            .expect("create fixture");
        fs::create_dir_all(source.join("EN").join("(settings)").join("soft"))
            .expect("create fixture");
        fs::write(source.join("EN").join("PedSkills").join("pedskills.asi"), b"asi")
            .expect("write fixture");
        fs::write(
            source.join("EN").join("(settings)").join("hard").join("pedskills.ini"),
            b"hard",
        )
        .expect("write fixture");
        fs::write(
            source.join("EN").join("(settings)").join("soft").join("pedskills.ini"),
            b"soft",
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
        options.includes.insert("EN".to_string());
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| {
                operation.source_root.contains("PedSkills")
            }),
            "the language selection installs the payload: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("(settings)")),
            "nested settings choices stay unselected: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
