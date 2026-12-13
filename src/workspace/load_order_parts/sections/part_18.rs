
    #[test]
    fn root_targets_let_folder_named_rules_find_the_mod()
    {
        let mods = vec![
            MatchableMod {
                id: "rosa_evolved_june".to_string(),
                haystack: normalize_match_text(
                    "rosa_evolved_june modloader/RoSA Project Evolved",
                ),
                active: true,
            },
            MatchableMod {
                id: "proper_fixes_for_rosa_evolved".to_string(),
                haystack: normalize_match_text("proper_fixes_for_rosa_evolved modloader/Proper Fixes"),
                active: true,
            },
        ];
        assert_eq!(
            match_mods(&mods, "RoSA Project Evolved"),
            vec!["rosa_evolved_june".to_string()]
        );
        assert_eq!(
            match_mods(&mods, "Proper Fixes"),
            vec!["proper_fixes_for_rosa_evolved".to_string()]
        );
    }
