
    #[test]
    fn selecting_a_language_container_includes_its_children()
    {
        let root = test_root("language_container");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("EN").join("Improved Streaming")).expect("create fixture");
        fs::create_dir_all(source.join("PT").join("Improved Streaming")).expect("create fixture");
        fs::write(
            source.join("EN").join("Improved Streaming").join("stream.asi"),
            b"asi",
        )
        .expect("write fixture");
        fs::write(
            source.join("PT").join("Improved Streaming").join("stream.asi"),
            b"asi",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.is_empty(),
            "no language is selected by default: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        let mut english = options.clone();
        english.includes.insert("EN".to_string());
        let plan = build_install_plan(&report, &english);
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root.contains("EN")),
            "selecting the container selects its child: {:?}",
            plan.operations
                .iter()
                .map(|operation| &operation.source_root)
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("PT")),
            "the other language stays unselected"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
