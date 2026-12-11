
    #[test]
    fn active_profile_defaults_then_persists()
    {
        let game_root = test_root("active_profile");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        assert_eq!(read_active_profile(&game_root), "default");

        create_profile(&game_root, "racing").expect("the test fixture is created before this assertion reads it");
        set_active_profile(&game_root, "racing").expect("the test fixture is created before this assertion reads it");
        assert_eq!(read_active_profile(&game_root), "racing");
        remove_test_profile(&game_root);
    }
