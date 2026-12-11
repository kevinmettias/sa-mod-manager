
    #[test]
    fn profile_json_round_trips_through_serde()
    {
        let game_root = test_root("profile_round_trip");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let mut root_overrides = BTreeMap::new();
        root_overrides.insert(
            "cleo".to_string(),
            ProfileRootOverride {
                enabled: Some(false),
                target: Some("CLEO_custom".to_string()),
            },
        );
        let mut launch_env = BTreeMap::new();
        launch_env.insert("SA_TEST".to_string(), "1".to_string());
        // A hand-added custom field the manager does not model.
        let mut extra = BTreeMap::new();
        extra.insert(
            "notes".to_string(),
            serde_json::Value::String("my custom profile note".to_string()),
        );
        let profile = ProfileJson {
            name: "roundtrip".to_string(),
            mods: vec![ProfileModEntry {
                id: "cleo".to_string(),
                enabled: true,
                load_order: SAMPLE_DISPLACED_LOAD_ORDER,
                config: game_root
                    .join(".sa-mod-manager")
                    .join("mods")
                    .join("cleo")
                    .join("mod.json"),
                root_overrides,
            }],
            launch_args: vec!["-windowed".to_string(), "-nointro".to_string()],
            launch_env,
            extra,
            game_root_override: Some(PathBuf::from("Z:/Custom Install")),
            variant: Some("iv-ce".to_string()),
            launch_executable: Some("PlayGTAIV.exe".to_string()),
            load_order_rules: vec![ProfileOrderRule {
                before: "cleo".to_string(),
                after: "modloader".to_string(),
                ..Default::default()
            }],
        };

        write_profile_json(&game_root, &profile).expect("the test fixture is created before this assertion reads it");
        let read = load_profile_for_edit(&game_root, "roundtrip").expect("the test fixture is created before this assertion reads it");

        assert_eq!(read.name, profile.name);
        assert_eq!(read.launch_args, profile.launch_args);
        assert_eq!(read.launch_env, profile.launch_env);
        assert_eq!(read.variant.as_deref(), Some("iv-ce"));
        assert_eq!(read.launch_executable.as_deref(), Some("PlayGTAIV.exe"));
        assert_eq!(read.load_order_rules.len(), 1);
        assert_eq!(read.load_order_rules[0].before, "cleo");
        assert_eq!(read.mods.len(), 1);
        assert_eq!(read.mods[0].id, "cleo");
        assert!(read.mods[0].enabled);
        assert_eq!(read.mods[0].load_order, SAMPLE_DISPLACED_LOAD_ORDER);
        let over = read.mods[0].root_overrides.get("cleo").expect("the test fixture is created before this assertion reads it");
        assert_eq!(over.enabled, Some(false));
        assert_eq!(over.target.as_deref(), Some("CLEO_custom"));
        // The unmodeled field survived the write/read round-trip.
        assert_eq!(
            read.extra.get("notes").and_then(serde_json::Value::as_str),
            Some("my custom profile note")
        );
        // A portable profile's explicit game root survives the round-trip instead
        // of being overwritten with the operating install.
        assert_eq!(
            read.game_root_override,
            Some(PathBuf::from("Z:/Custom Install"))
        );
        remove_test_profile(&game_root);
    }
