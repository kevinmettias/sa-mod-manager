

    #[test]
    fn a_translation_container_splits_into_per_language_roots()
    {
        let root = test_root("translation_split");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        for folder in a_translation_container_splits_into_per_language_roots_cases()
        {
            fs::create_dir_all(source.join(folder)).expect("create fixture");
        }
        fs::write(source.join("(translation)/(en - default)/text.fxt"), b"EN").expect("write fixture");
        fs::write(source.join("(translation)/(pt-br)/text.fxt"), b"PT").expect("write fixture");
        fs::write(source.join("Main/thing.dff"), b"model").expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with("(en - default)")),
            "the English language folder is an option: {:?}",
            report.option_groups
        );
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with("(pt-br)"))
        );
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.contains("translation")),
            "translations are skipped unless selected"
        );
        let mut selected = options.clone();
        selected
            .includes
            .insert("(translation)/(en - default)".to_string());
        let plan = build_install_plan(&report, &selected);
        let chosen = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.contains("en - default"))
            .expect("the selected language installs");
        assert_eq!(
            chosen.target_root,
            game_root.join("CLEO").join("cleo_text"),
            "language text lands flat in cleo_text"
        );
        assert_eq!(chosen.file_count, 1);
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }


    /// Cases for `a_translation_container_splits_into_per_language_roots`, declared apart from the logic that reads them.
    fn a_translation_container_splits_into_per_language_roots_cases() -> Vec<&'static str>
    {
        return vec!["(translation)/(en - default)", "(translation)/(pt-br)", "Main"];
    }