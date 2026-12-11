
    #[test]
    fn a_credit_line_is_not_a_dependency_instruction()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-credit-line-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("credit.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Model from: Forza 4, Forza Horizon 2, Need for Speed Rivals\nYou need OpenIV to install these files.\n",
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
                .any(|text| text.contains("Model from") || text.contains("Need for Speed")),
            "an asset credit is not a dependency: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
