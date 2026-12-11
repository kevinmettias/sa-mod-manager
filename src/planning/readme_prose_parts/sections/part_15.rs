
    #[test]
    fn a_changelog_is_not_installation_guidance()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-changelog-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("changelog.zip");
        write_zip_package(
            &package,
            &[
                ("readme.txt", "Copy the payload folder to the game root.
"),
                (
                    "Changelog.txt",
                    "FIX: victims that needed saving no longer go missing.
Copy the old folder to the museum.
",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let texts: Vec<&str> = report
            .readme_instructions
            .iter()
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            texts.iter().any(|text| text.contains("payload")),
            "the readme instruction is kept: {texts:?}"
        );
        assert!(
            texts
                .iter()
                .all(|text| !text.contains("victims") && !text.contains("museum")),
            "a changelog line is not an instruction: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
