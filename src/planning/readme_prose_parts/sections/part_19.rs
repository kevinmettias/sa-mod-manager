
    #[test]
    fn a_game_named_folder_dropped_at_the_root_is_its_contents()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-game-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").fixture("write fixture");
        let package = root.join("trilogy.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Drag & Drop the folders from mod's \"GTAIV\" folder, into your own game.
",
                ),
                ("GTAIV/pc/models/x.wdr", "x"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze package");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.action == ReadmeAction::Copy)
            .fixture("copy parsed");
        assert_eq!(
            copy.target.as_deref(),
            Some("."),
            "a folder named like the game is dropped as its contents: {copy_text:?}",
            copy_text = copy.text
        );
        crate::test_support::remove_fixture_tree(&root);
    }
