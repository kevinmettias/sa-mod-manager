
    #[test]
    fn copy_rename_delete_lifecycle_and_default_is_protected()
    {
        let game_root = test_root("profile_lifecycle");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        create_profile(&game_root, "base").expect("the test fixture is created before this assertion reads it");

        copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" }).expect("the test fixture is created before this assertion reads it");
        assert!(profile_json_path(&game_root, "clone").exists());
        assert!(copy_profile(&game_root, ProfileCopyRequest { source_name: "base", dest_name: "clone" }).is_err()); // no clobber

        rename_profile(&game_root, ProfileRenameRequest { old_name: "clone", new_name: "renamed" }).expect("the test fixture is created before this assertion reads it");
        assert!(!profile_json_path(&game_root, "clone").exists());
        assert!(profile_json_path(&game_root, "renamed").exists());

        delete_profile(&game_root, "renamed").expect("the test fixture is created before this assertion reads it");
        assert!(!profile_json_path(&game_root, "renamed").exists());

        assert!(delete_profile(&game_root, "default").is_err());
        assert!(rename_profile(&game_root, ProfileRenameRequest { old_name: "default", new_name: "x" }).is_err());
        remove_test_profile(&game_root);
    }
