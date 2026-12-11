
    #[test]
    fn a_quoted_alternative_keeps_the_option_grouping()
    {
        let root = test_root("quoted_alternative_options");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("source");
        fs::create_dir_all(source.join("Waxed")).expect("create fixture");
        fs::create_dir_all(source.join("Pubic")).expect("create fixture");
        fs::write(source.join("Waxed").join("same.txd"), b"waxed").expect("write fixture");
        fs::write(source.join("Pubic").join("same.txd"), b"pubic").expect("write fixture");
        fs::write(
            source.join("Readme.txt"),
            "Installation:\nExtract the \"Waxed\" or \"Pubic\" folder to your Modloader folder.\n",
        )
        .expect("write fixture");
        let report = analyze_package(&source, &game_root).expect("analyze fixture");
        assert!(
            report.option_groups.iter().any(|option| option == "Waxed"),
            "\"or\" alternatives stay options: {:?}",
            report.option_groups
        );
        assert!(
            report.option_groups.iter().any(|option| option == "Pubic"),
            "\"or\" alternatives stay options: {:?}",
            report.option_groups
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
