
    #[test]
    fn launch_args_persist_and_survive_profile_edits()
    {
        let game_root = test_root("launch_args");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        create_profile(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
        let expected = vec!["-windowed".to_string(), "-nointro".to_string()];
        set_profile_launch_args(&game_root, "windowed", expected.clone()).expect("the test fixture is created before this assertion reads it");

        let (args, _env) = profile_launch_settings(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
        assert_eq!(args, expected);

        set_profile_variant(&game_root, "windowed", Some("eflc".to_string())).expect("the test fixture is created before this assertion reads it");
        assert_eq!(
            profile_variant(&game_root, "windowed").expect("the test fixture is created before this assertion reads it").as_deref(),
            Some("eflc")
        );

        // Editing the mod list (add_mod reads then rewrites) must not drop launch args.
        let config = write_minimal_mod_config(&game_root, "cleo");
        add_mod_to_profile_json(&game_root, "windowed", &config).expect("the test fixture is created before this assertion reads it");
        let (after_edit, _) = profile_launch_settings(&game_root, "windowed").expect("the test fixture is created before this assertion reads it");
        assert_eq!(after_edit, expected);

        // Copy carries launch args to the new profile.
        copy_profile(&game_root, ProfileCopyRequest { source_name: "windowed", dest_name: "windowed_copy" }).expect("the test fixture is created before this assertion reads it");
        let (copied, _) = profile_launch_settings(&game_root, "windowed_copy").expect("the test fixture is created before this assertion reads it");
        assert_eq!(copied, expected);
        assert_eq!(
            profile_variant(&game_root, "windowed_copy").expect("the test fixture is created before this assertion reads it").as_deref(),
            Some("eflc")
        );
        set_profile_variant(&game_root, "windowed", None).expect("the test fixture is created before this assertion reads it");
        assert!(profile_variant(&game_root, "windowed").expect("the test fixture is created before this assertion reads it").is_none());
        remove_test_profile(&game_root);
    }
