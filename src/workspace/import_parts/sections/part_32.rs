
    #[test]
    fn a_preview_plans_roots_without_creating_state()
    {
        let root = test_root("import_preview");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("-Main")).expect("create fixture");
        fs::write(source.join("Installation.txt"), "Installation:\nENG:\n-Copy the contents the \"-Main\" in your GTA San Andreas\n")
            .expect("write fixture");
        fs::write(source.join("-Main").join("enbseries.asi"), b"asi").expect("write fixture");
        fs::write(source.join("-Main").join("enbseries.ini"), b"[GLOBAL]\n").expect("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let prepared = prepare_import(&source, &options, OptionSelection::DeclaredOnly)
            .expect("preview plan");
        assert_eq!(prepared.plan.operations.len(), 1);
        assert!(prepared.plan.operations[0].source_root.ends_with("-Main"));
        assert_eq!(prepared.plan.operations[0].target_root, game_root);
        assert!(
            !state_directory(&game_root).exists(),
            "a preview writes no library, profile or state"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
