
    #[test]
    fn a_loader_named_without_a_space_is_named()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-loader-name-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Drop Example.asi to your game folder (you need to have Scripthook and AsiLoader installed).
",
                ),
                ("Example.asi", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let targets: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Requires)
            .filter_map(|instruction| instruction.target.as_deref())
            .collect();
        assert!(
            targets.contains(&"ASI Loader"),
            "the loader is named: {targets:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
