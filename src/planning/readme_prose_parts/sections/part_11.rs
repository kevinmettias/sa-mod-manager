
    #[test]
    fn an_external_download_is_a_requirement_not_a_copy()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-external-download-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
        let package = root.join("external.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "FIRST, use this mod and install it.\nhttps://example.com/gameconfig\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        assert!(
            report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires
                    && instruction
                        .target
                        .as_deref()
                        .is_some_and(|target| target.contains("example.com/gameconfig"))
            }),
            "the link becomes the requirement: {texts:?}",
            texts = report
                .readme_instructions
                .iter()
                .map(|instruction| {
                    (
                        instruction.text.as_str(),
                        instruction.action.to_string(),
                        instruction.target.as_deref(),
                    )
                })
                .collect::<Vec<_>>()
        );
        assert!(
            !report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Copy && instruction.text.contains("FIRST")
            }),
            "a download is not a copy of package content"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
