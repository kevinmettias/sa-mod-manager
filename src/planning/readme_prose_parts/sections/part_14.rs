
    #[test]
    fn prose_that_mentions_install_is_not_an_install_step()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-install-prose-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("prose.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "# Your coop partner will look like he also installed this mod
Install Instructions
Copy the payload folder to the game root.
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
            report
                .readme_instructions
                .iter()
                .any(|instruction| instruction.action == ReadmeAction::Copy),
            "the real copy is kept: {texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("coop partner") || text == &"Install Instructions"),
            "'installed' as a state and an 'Install Instructions' title are not steps: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
