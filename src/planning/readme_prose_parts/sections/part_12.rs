
    #[test]
    fn a_download_link_after_a_resolved_copy_does_not_override_it()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-copy-with-link-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAV.exe"), b"exe").expect("write fixture");
        let package = root.join("copy-link.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Copy the preset folder to your game folder.\nhttps://example.com/extra\n",
                ),
                ("preset/settings.ini", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.action == ReadmeAction::Copy)
            .expect("the copy is kept");
        assert!(
            copy.source
                .as_deref()
                .is_some_and(|source| source.ends_with("preset")),
            "the named package folder stays the source: {copy_text:?}",
            copy_text = copy.text
        );
        assert!(
            !report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires
                    && instruction
                        .target
                        .as_deref()
                        .is_some_and(|target| target.contains("example.com"))
            }),
            "a trailing link does not turn a resolved copy into a requirement"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
