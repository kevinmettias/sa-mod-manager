
    #[test]
    fn a_named_folder_root_collapses_its_own_split_operation()
    {
        let root = test_root("folder_root_split");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("Main").join("CLEO")).expect("create fixture");
        fs::write(source.join("Main").join("model.dff"), b"model").expect("write fixture");
        fs::write(source.join("Main").join("CLEO").join("script.cs"), b"script")
            .expect("write fixture");
        fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the folder \"Main\" to your Modloader folder.\n",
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
        assert_eq!(
            plan.operations.len(),
            1,
            "the author's folder is one root: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert_eq!(plan.operations[0].source_root, "Main");
        assert!(
            plan.operations[0]
                .target_root
                .starts_with(game_root.join("modloader")),
            "the folder goes to ModLoader as the readme says"
        );
        assert_eq!(plan.operations[0].file_count, SAMPLE_FILE_COUNT);
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
