
    #[test]
    fn choosing_a_new_winner_for_a_file_replaces_the_old_one()
    {
        // Winner patterns match without regard to case or separator, but a
        // new choice was stored beside the old one when spelled differently.
        // Two claims naming different mods suppress each other, so the file
        // stopped being deployed at all. A winner typed with a stray space
        // was also stored with it and then matched no mod.
        let game_root = test_root("profile_winner_replace");
        const SAMPLE_LOAD_ORDER: i32 = 100;
        let entry = |id: &str| ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: game_root.join("mods").join(id).join("mod.json"),
            root_overrides: BTreeMap::new(),
        };
        write_profile_json(
            &game_root,
            &ProfileJson {
                name: "p".to_string(),
                mods: vec![entry("a"), entry("b")],
                ..Default::default()
            },
        )
        .expect("write profile");

        set_profile_winner(&game_root, "p", "CLEO/Shared.cs", Some("a"))
            .fixture("first winner");
        set_profile_winner(&game_root, "p", "cleo\\shared.cs", Some(" b "))
            .fixture("new winner");

        let profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        let winners = profile
            .extra
            .get("winners")
            .and_then(serde_json::Value::as_object)
            .cloned()
            .unwrap_or_default();
        assert_eq!(winners.len(), 1, "one claim for the file: {winners:?}");
        assert_eq!(winners.values().next().and_then(serde_json::Value::as_str), Some("b"));

        // Skip patterns match the same way: un-skipping a file spelled with
        // the other separator left it skipped while the command succeeded.
        set_profile_skip_file(
            &game_root,
            "p",
            "data\\Shared.dat",
            ProfileModActivation::Enabled,
        )
        .fixture("skip");
        set_profile_skip_file(
            &game_root,
            "p",
            "DATA/shared.dat",
            ProfileModActivation::Disabled,
        )
        .fixture("unskip");
        assert!(
            !load_profile_for_edit(&game_root, "p")
                .expect("read profile")
                .extra
                .contains_key("skip_files"),
            "the file is no longer skipped"
        );
        remove_test_profile(&game_root);
    }

    fn remove_test_profile(path: &Path)
    {
        if path.exists()
        {
            fs::remove_dir_all(path).fixture("the test fixture is created before this assertion reads it");
        }
    }
