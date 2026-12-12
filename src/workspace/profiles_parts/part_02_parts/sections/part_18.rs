
    #[test]
    fn ignore_files_and_priority_overrides_round_trip()
    {
        let game_root = test_root("profile_ignore");
        write_profile_json(
            &game_root,
            &ProfileJson {
                name: "p".to_string(),
                mods: vec![ProfileModEntry {
                    id: "winner".to_string(),
                    enabled: true,
                    load_order: SAMPLE_LOAD_ORDER,
                    config: game_root.join("mods").join("winner").join("mod.json"),
                    root_overrides: BTreeMap::new(),
                }],
                ..Default::default()
            },
        )
        .fixture("write profile");

        set_profile_ignore_file(&game_root, "p", "weapon.dat", ProfileModActivation::Enabled).fixture("ignore");
        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        assert!(profile
            .extra
            .get("ignore_files")
            .and_then(serde_json::Value::as_array)
            .map(|items| items.iter().any(|value| value.as_str() == Some("weapon.dat")))
            .unwrap_or(false));

        set_profile_ignore_file(&game_root, "p", "WEAPON.DAT", ProfileModActivation::Disabled).fixture("unignore");
        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        assert!(!profile.extra.contains_key("ignore_files"));

        set_profile_skip_file(&game_root, "p", "*.cs", ProfileModActivation::Enabled).fixture("skip");
        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        assert_eq!(
            profile
                .extra
                .get("skip_files")
                .and_then(serde_json::Value::as_array)
                .map(Vec::len),
            Some(1)
        );
        set_profile_skip_file(&game_root, "p", "*.cs", ProfileModActivation::Disabled).fixture("unskip");
        assert!(!load_profile_for_edit(&game_root, "p")
            .fixture("read profile")
            .extra
            .contains_key("skip_files"));

        set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("winner")).fixture("winner");
        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        assert_eq!(
            profile
                .extra
                .get("winners")
                .and_then(|value| value.get("CLEO/shared.cs"))
                .and_then(serde_json::Value::as_str),
            Some("winner")
        );
        // A winner naming a mod outside the profile would suppress every copy of
        // the destination and never materialize one, so it is rejected outright.
        assert!(set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("missing")).is_err());
        assert!(set_profile_winner(&game_root, "p", "CLEO/shared.cs", Some("  ")).is_err());
        set_profile_winner(&game_root, "p", "CLEO/shared.cs", None).fixture("clear winner");
        assert!(!load_profile_for_edit(&game_root, "p")
            .fixture("read profile")
            .extra
            .contains_key("winners"));

        set_profile_folder_priority(&game_root, "p", "Proper Fixes", Some(SAMPLE_PRIORITY)).fixture("priority");
        let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
        assert_eq!(overrides.get("Proper Fixes"), Some(&SAMPLE_PRIORITY));
        set_profile_folder_priority(&game_root, "p", "proper fixes", None).fixture("clear");
        assert!(read_modloader_overrides(&state_directory(&game_root), "p").is_empty());
        remove_test_profile(&game_root);
    }
