
    #[test]
    fn adding_a_mod_the_profile_already_has_keeps_its_place_and_overrides()
    {
        // Re-adding (a storefront reinstall, a composed package re-import,
        // `profile-add`) dropped the entry and appended a fresh one: the mod
        // jumped to the end of the load order and lost its root overrides.
        let game_root = test_root("profile_readd");
        ensure_state(&game_root).fixture("create state");
        create_profile(&game_root, "p").fixture("create profile");
        let configs: Vec<PathBuf> = ["a", "m", "b"]
            .into_iter()
            .map(|id| write_minimal_mod_config(&game_root, id))
            .collect();
        for config in &configs
        {
            add_mod_to_profile_json(&game_root, "p", config).fixture("add");
        }
        let mut profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        let entry = profile
            .mods
            .iter_mut()
            .find(|entry| entry.id == "m")
            .fixture("m is in the profile");
        entry.enabled = false;
        entry.root_overrides.insert(
            "payload".to_string(),
            ProfileRootOverride {
                enabled: Some(false),
                target: None,
            },
        );
        write_profile_json(&game_root, &profile).fixture("write profile");

        add_mod_to_profile_json(&game_root, "p", &configs[1]).fixture("add again");

        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        let order: Vec<&str> = profile.mods.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(order, vec!["a", "m", "b"], "m keeps its place");
        let entry = profile.mods.iter().find(|entry| entry.id == "m").fixture("m");
        assert!(entry.root_overrides.contains_key("payload"), "m keeps its overrides");
        assert!(entry.enabled, "adding puts it in the active set");
        remove_test_profile(&game_root);
    }
