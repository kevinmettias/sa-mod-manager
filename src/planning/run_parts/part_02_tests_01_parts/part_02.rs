
    #[test]
    fn materialize_profile_rejects_duplicate_enabled_mod_ids()
    {
        let game_root = test_root("materialize_duplicate_profile_id");
        let source = game_root.join("sources").join("dup");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("dup")
            .join("mod.json");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("file.txt"), "payload").expect("the test fixture is created before this assertion reads it");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &config,
            "dup",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/dup",
            },
        );
        write_profile_entries(
            &game_root,
            &[
                test_profile_entry("dup", TestModState::Enabled, FIRST_LOAD_ORDER, &config),
                test_profile_entry("dup", TestModState::Enabled, SECOND_LOAD_ORDER, &config),
            ],
        );

        let err = materialize_profile_for_run(&game_root, "default")
            .unwrap_err()
            .to_string();

        assert!(err.contains("duplicate enabled mod id"));
        assert!(!game_root.join("modloader").join("dup").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn materialize_profile_rejects_missing_enabled_mod_config_before_copying()
    {
        let game_root = test_root("materialize_missing_config");
        let missing_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("missing")
            .join("mod.json");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_profile_entries(
            &game_root,
            &[test_profile_entry("missing", TestModState::Enabled, FIRST_LOAD_ORDER, &missing_config)],
        );

        let err = materialize_profile_for_run(&game_root, "default")
            .unwrap_err()
            .to_string();

        // Preflight now blocks an enabled mod with an unreadable config before
        // materialization starts, instead of aborting mid-copy.
        assert!(err.contains("no readable mod.json"));
        assert!(!game_root.join("modloader").join("missing").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }
