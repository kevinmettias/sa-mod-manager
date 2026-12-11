
    #[test]
    fn replace_import_source_removes_stale_files()
    {
        let root = test_root("replace_removes_stale");
        let source = root.join("source");
        let staged = root.join(".pending-source-test");
        fs::create_dir_all(&source)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&staged)
            .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("old_only.txt"), "old")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("shared.txt"), "old")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(staged.join("shared.txt"), "new")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(staged.join("new_only.txt"), "new")
            .expect("the test fixture is created before this assertion reads it");

        replace_import_source(&source, &staged, "test_mod")
            .expect("the test fixture is created before this assertion reads it");

        assert!(!source.join("old_only.txt").exists());
        assert_eq!(
            fs::read_to_string(source.join("shared.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "new"
        );
        assert_eq!(
            fs::read_to_string(source.join("new_only.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "new"
        );
        assert!(!staged.exists());
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
