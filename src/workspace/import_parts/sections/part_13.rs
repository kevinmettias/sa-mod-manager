
    #[test]
    fn replace_import_source_restores_old_source_when_new_source_cannot_move()
    {
        let root = test_root("replace_restores_old");
        let source = root.join("source");
        let staged = root.join(".missing-pending-source-test");
        fs::create_dir_all(&source)
            .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("existing.txt"), "old")
            .expect("the test fixture is created before this assertion reads it");

        let result = replace_import_source(&source, &staged, "test_mod");

        assert!(result.is_err());
        assert_eq!(
            fs::read_to_string(source.join("existing.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "old"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
