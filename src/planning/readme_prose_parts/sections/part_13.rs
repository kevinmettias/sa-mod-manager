
    #[test]
    fn a_game_5_root_phrase_targets_the_game_root()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-gta5-root-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        let package = root.join("remastered.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Drag and drop \"mods\" folder inside your GTA 5 directory.\n",
                ),
                ("mods/x64/dlc.rpf", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.action == ReadmeAction::Copy)
            .expect("the copy is parsed");
        assert!(
            copy.source
                .as_deref()
                .is_some_and(|source| source.ends_with("mods")),
            "the quoted folder is the source: {copy_text:?}",
            copy_text = copy.text
        );
        assert_eq!(
            copy.target.as_deref(),
            Some("./mods"),
            "the named folder lands inside the GTA 5 root: {copy_text:?}",
            copy_text = copy.text
        );
        crate::test_support::remove_fixture_tree(&root);
    }
