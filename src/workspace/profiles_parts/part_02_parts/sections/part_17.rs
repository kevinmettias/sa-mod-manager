
    #[test]
    fn legacy_bare_bool_root_override_still_reads()
    {
        let game_root = test_root("legacy_override");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let path = state_directory(&game_root)
            .join("profiles")
            .join("legacy.json");
        // Old on-disk format used a bare bool for the override value.
        fs::write(
            &path,
            concat!(
                "{\n",
                "  \"name\": \"legacy\",\n",
                "  \"mods\": [\n",
                "    { \"id\": \"cleo\", \"enabled\": true, \"load_order\": 100,\n",
                "      \"config\": \"x/mod.json\", \"root_overrides\": { \"CLEO\": false } }\n",
                "  ]\n",
                "}\n"
            ),
        )
        .expect("the test fixture is created before this assertion reads it");

        let read = load_profile_for_edit(&game_root, "legacy").expect("the test fixture is created before this assertion reads it");
        let over = read.mods[0].root_overrides.get("CLEO").expect("the test fixture is created before this assertion reads it");
        assert_eq!(over.enabled, Some(false));
        assert_eq!(over.target, None);
        remove_test_profile(&game_root);
    }
