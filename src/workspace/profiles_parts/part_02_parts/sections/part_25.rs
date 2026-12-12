
    #[test]
    fn a_folder_priority_set_in_another_case_replaces_the_old_one()
    {
        // Clearing a folder's priority matched it without case, but setting
        // one stored the name as typed. `mymod` then `MyMod` kept both, and
        // modloader.ini took whichever key sorts last, not the newest value.
        let game_root = test_root("profile_priority_case");
        write_profile_json(
            &game_root,
            &ProfileJson {
                name: "p".to_string(),
                ..Default::default()
            },
        )
        .fixture("write profile");
        // literal: allow: the fixture value is the specimen under judgment
        let earlier = 50;
        // literal: allow: the fixture value is the specimen under judgment
        let newest = 10;
        set_profile_folder_priority(&game_root, "p", "mymod", Some(earlier)).fixture("priority");
        set_profile_folder_priority(&game_root, "p", "MyMod", Some(newest)).fixture("priority again");

        let overrides = read_modloader_overrides(&state_directory(&game_root), "p");
        assert_eq!(overrides.len(), 1, "one folder, one priority: {overrides:?}");
        let rendered = crate::workspace::modloader_priority::write_priority_section(
            crate::workspace::modloader_priority::PrioritySectionWrite {
                existing: "[Profiles.Default.Priority]\n",
                profile: "Default",
                // literal: allow: the fixture value is the specimen under judgment
                limit: 100,
                overrides: &overrides,
            },
        );
        assert!(rendered.contains(&format!("MyMod={newest}")), "{rendered}");
        remove_test_profile(&game_root);
    }
