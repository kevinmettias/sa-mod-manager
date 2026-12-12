    #[test]
    fn a_winner_or_skip_respelled_as_a_run_reads_it_replaces_the_old_one()
    {
        // A run reads `./data/x.cfg` as `data/x.cfg` and folds case beyond
        // ASCII. Setting a winner compared spellings ASCII-only and kept the
        // `./`, so a new choice for `машина.dff` after one for `МАШИНА.dff`
        // was stored beside it: the two claims named different mods,
        // suppressed each other, and the file was deployed by neither.
        let game_root = test_root("profile_winner_respelled");
        const SAMPLE_LOAD_ORDER: i32 = 100;
        // One claim for the model and one for the config.
        const FILES_CLAIMED: usize = 2;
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
        .fixture("write profile");
        let winners = || {
            return load_profile_for_edit(&game_root, "p")
                .fixture("read profile")
                .extra
                .get("winners")
                .and_then(serde_json::Value::as_object)
                .cloned()
                .unwrap_or_default();
        };

        set_profile_winner(&game_root, "p", "models/МАШИНА.dff", Some("a")).fixture("first winner");
        set_profile_winner(&game_root, "p", "models/машина.dff", Some("b")).fixture("new winner");
        assert_eq!(winners().len(), 1, "one claim for the file: {:?}", winners());
        set_profile_winner(&game_root, "p", "./data/x.cfg", Some("a")).fixture("first winner");
        set_profile_winner(&game_root, "p", "data/x.cfg", Some("b")).fixture("new winner");
        assert_eq!(winners().len(), FILES_CLAIMED, "one claim for each file: {:?}", winners());

        set_profile_skip_file(&game_root, "p", "./ДАННЫЕ/x.dat", ProfileModActivation::Enabled).fixture("skip");
        set_profile_skip_file(&game_root, "p", "данные/x.dat", ProfileModActivation::Disabled).fixture("unskip");
        assert!(
            !load_profile_for_edit(&game_root, "p").fixture("read profile").extra.contains_key("skip_files"),
            "the file is no longer skipped"
        );
        remove_test_profile(&game_root);
    }
