
    #[test]
    fn advice_lines_do_not_become_dependency_instructions()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-advice-line-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("advice.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "In the case you want to update settings from the XML file, you will need to press the key assigned to the \"ReloadSettings\" option.\nsettings_menu.ini should contain all info you need.\nYou need OpenIV to install these files.\n",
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
            report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires
                    && instruction.text.contains("OpenIV")
            }),
            "the real requirement is kept: {texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("press the key") || text.contains("should contain")),
            "usage advice is not a dependency: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
