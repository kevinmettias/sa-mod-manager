
    #[test]
    fn deleting_active_profile_resets_active_to_default()
    {
        let game_root = test_root("delete_active");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        create_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");
        set_active_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");

        delete_profile(&game_root, "temp").expect("the test fixture is created before this assertion reads it");
        assert_eq!(read_active_profile(&game_root), "default");
        remove_test_profile(&game_root);
    }
