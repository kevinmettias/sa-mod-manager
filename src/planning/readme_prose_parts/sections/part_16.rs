
    #[test]
    fn installer_ui_and_desktop_edits_are_not_copy_steps()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-installer-prose-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
        let package = root.join("installer-prose.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Select the CityLights OIV file > 'Open' > 'Install'.
Extract dlclist.xml to your desktop and edit it.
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
            texts.iter().any(|text| text.contains("payload folder")),
            "the real copy is kept: {texts:?}"
        );
        assert!(
            texts
                .iter()
                .all(|text| !text.contains("CityLights OIV") && !text.contains("desktop")),
            "installer UI and desktop editing are not package copies: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
