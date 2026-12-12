    #[test]
    fn unignoring_a_file_removes_every_spelling_of_it()
    {
        // ModLoader reads `data\\x.cfg` and `data/x.cfg` as one pattern, and
        // un-skipping already removes every spelling of a skip. Un-ignoring
        // compared the text as typed and removed one match: under the other
        // separator, or with a second spelling in the list, the file stayed
        // ignored while the command reported success.
        let game_root = test_root("profile_unignore_spellings");
        write_profile_json(&game_root, &ProfileJson { name: "p".to_string(), ..Default::default() })
            .fixture("write profile");
        let ignored = || {
            return load_profile_for_edit(&game_root, "p")
                .fixture("read profile")
                .extra
                .get("ignore_files")
                .and_then(serde_json::Value::as_array)
                .cloned()
                .unwrap_or_default();
        };
        set_profile_ignore_file(&game_root, "p", "data/handling.cfg", ProfileModActivation::Enabled).fixture("ignore");
        set_profile_ignore_file(&game_root, "p", "DATA\\handling.cfg", ProfileModActivation::Enabled)
            .fixture("ignore again under another spelling");
        assert_eq!(ignored().len(), 1, "one pattern for one file: {:?}", ignored());
        let mut profile = load_profile_for_edit(&game_root, "p").fixture("read profile");
        if let Some(items) = profile.extra.get_mut("ignore_files").and_then(serde_json::Value::as_array_mut)
        {
            items.push(serde_json::Value::String("Data/Handling.cfg".to_string()));
        }
        write_profile_json(&game_root, &profile).fixture("a second spelling added by hand");

        set_profile_ignore_file(&game_root, "p", "data\\handling.cfg", ProfileModActivation::Disabled).fixture("unignore");

        assert!(ignored().is_empty(), "the file is no longer ignored: {:?}", ignored());
        remove_test_profile(&game_root);
    }
