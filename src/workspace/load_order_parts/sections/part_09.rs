
    #[test]
    fn exact_id_match_wins_over_substring()
    {
        let mods = matchable_mod(&["rosa", "rosa-project-evolved", "proper-fixes"]);
        assert_eq!(match_mods(&mods, "rosa"), vec!["rosa".to_string()]);
        assert_eq!(
            match_mods(&mods, "proper_fixes"),
            vec!["proper-fixes".to_string()]
        );
        assert_eq!(
            match_mods(&mods, "project"),
            vec!["rosa-project-evolved".to_string()]
        );
        assert!(match_mods(&mods, "absent").is_empty());
    }
