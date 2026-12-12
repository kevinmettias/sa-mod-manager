
    #[test]
    fn copying_everything_from_a_folder_flattens_it()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-flatten-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").fixture("write fixture");
        let package = root.join("flatten.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Copy everything from the folder \"To GTA Root Folder\" into your GTA San Andreas directory.
",
                ),
                ("To GTA Root Folder/modloader/Plug/x.cs", "x"),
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
            "everything from the folder is flattened: {copy_text:?}",
            copy_text = copy.text
        );
        crate::test_support::remove_fixture_tree(&root);
    }
