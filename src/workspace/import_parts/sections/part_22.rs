
    #[test]
    fn a_multi_loader_sentence_installs_each_loader_tree_whole()
    {
        let root = test_root("multi_loader_roots");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("CLEO").join("Urbanize").join("CS")).expect("create fixture");
        fs::create_dir_all(source.join("modloader").join("Urbanize")).expect("create fixture");
        fs::write(
            source.join("CLEO").join("Urbanize").join("CS").join("a.cs"),
            b"script",
        )
        .expect("write fixture");
        fs::write(
            source.join("modloader").join("Urbanize").join("b.dat"),
            b"data",
        )
        .expect("write fixture");
        fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the \"CLEO\" and \"modloader\" folders to your GTA SA folder.\n",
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
        let sources = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            sources,
            vec!["CLEO", "modloader"],
            "each loader folder is one whole root: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations[0].target_root.ends_with("CLEO"),
            "the CLEO tree stays under CLEO/"
        );
        assert!(
            plan.operations[1]
                .target_root
                .starts_with(game_root.join("modloader")),
            "the modloader tree stays under modloader/"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
