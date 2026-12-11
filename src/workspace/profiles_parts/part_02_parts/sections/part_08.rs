
    #[test]
    fn set_active_rejects_unknown_profile()
    {
        let game_root = test_root("active_unknown");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let err = set_active_profile(&game_root, "ghost")
            .unwrap_err()
            .to_string();
        assert!(err.contains("profile json not found"));
        remove_test_profile(&game_root);
    }
