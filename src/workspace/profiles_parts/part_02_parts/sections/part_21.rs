
    #[test]
    fn an_edit_writes_back_to_the_profile_file_it_read()
    {
        // A profile copied in Explorer keeps the original's `name`. Editing
        // the copy must change the copy, not overwrite the original; and a
        // `name` that is a path must not move the write outside profiles/.
        let root = test_root("profile_edit_identity");
        ensure_state(&root).expect("create state");
        let profiles = state_directory(&root).join("profiles");
        fs::write(profiles.join("default.json"), r#"{"name":"default","mods":[]}"#)
            .expect("write original");
        let original = fs::read(profiles.join("default.json")).expect("read original");
        fs::write(profiles.join("copy.json"), r#"{"name":"default","mods":[]}"#)
            .expect("write copy");
        fs::write(profiles.join("dropped.json"), r#"{"name":"../escaped","mods":[]}"#)
            .expect("write dropped-in profile");

        set_profile_variant(&root, "copy", Some("eflc".to_string())).expect("edit the copy");
        assert_eq!(
            profile_variant(&root, "copy").expect("read the copy"),
            Some("eflc".to_string()),
            "the edit lands in the file that was read"
        );
        assert_eq!(
            fs::read(profiles.join("default.json")).expect("read original"),
            original,
            "the original profile is untouched"
        );

        set_profile_variant(&root, "dropped", Some("eflc".to_string()))
            .expect("edit the dropped-in profile");
        assert!(
            !state_directory(&root).join("escaped.json").exists(),
            "a profile's name never moves a write outside profiles/"
        );
        assert_eq!(
            profile_variant(&root, "dropped").expect("read"),
            Some("eflc".to_string())
        );
        remove_test_profile(&root);
    }
