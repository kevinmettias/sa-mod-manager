    #[test]
    fn profile_root_override_disables_a_specific_install_root()
    {
        let game_root = test_root("root_override");
        let source = game_root.join("sources").join("mod");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("mod")
            .join("mod.json");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("file.txt"), "payload").expect("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &config,
            "mod",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/target",
            },
        );

        let mut overrides = BTreeMap::new();
        overrides.insert(
            "payload".to_string(),
            ProfileRootOverride {
                enabled: Some(false),
                target: None,
            },
        );
        let entry = ProfileModEntry {
            id: "mod".to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config: config.clone(),
            root_overrides: overrides,
        };
        write_profile_entries(&game_root, &[entry]);

        materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

        assert!(
            !game_root
                .join("modloader")
                .join("target")
                .join("file.txt")
                .exists(),
            "root disabled by profile override should not materialize"
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn profile_root_override_retargets_a_specific_install_root()
    {
        let game_root = test_root("root_retarget");
        let source = game_root.join("sources").join("mod");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("mod")
            .join("mod.json");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("file.txt"), "payload").expect("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &config,
            "mod",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/target",
            },
        );

        let mut overrides = BTreeMap::new();
        overrides.insert(
            "payload".to_string(),
            ProfileRootOverride {
                enabled: None,
                target: Some("modloader/retargeted".to_string()),
            },
        );
        let entry = ProfileModEntry {
            id: "mod".to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config: config.clone(),
            root_overrides: overrides,
        };
        write_profile_entries(&game_root, &[entry]);

        materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

        // Files land at the profile's overridden target, not the mod's default.
        assert!(
            game_root
                .join("modloader")
                .join("retargeted")
                .join("file.txt")
                .exists(),
            "root should materialize at the profile-overridden target"
        );
        assert!(
            !game_root
                .join("modloader")
                .join("target")
                .join("file.txt")
                .exists(),
            "root should not materialize at the mod's default target"
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }
