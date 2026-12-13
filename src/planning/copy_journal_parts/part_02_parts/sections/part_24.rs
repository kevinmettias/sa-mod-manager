
    #[test]
    fn a_winner_pattern_written_from_the_game_folder_still_matches()
    {
        // A `winners` pattern is a path relative to the game folder, and one
        // typed as such (`./data/handling.cfg`, `/data/handling.cfg`,
        // `.\\data\\handling.cfg`) is stored as typed. The matcher compared it
        // with `data/handling.cfg` literally, so the override never applied
        // and the run copied whichever mod loaded last. `skip_files` patterns
        // already drop that prefix.
        for pattern in a_winner_pattern_written_from_the_game_folder_still_matches_cases()
        {
            assert!(is_winner_pattern_match(pattern, "data/handling.cfg"), "{pattern}");
            assert!(!is_winner_pattern_match(pattern, "data/other.cfg"), "{pattern}");
        }
        assert!(is_winner_pattern_match("./*.cfg", "handling.cfg"));
    }


    /// Cases for `a_winner_pattern_written_from_the_game_folder_still_matches`, declared apart from the logic that reads them.
    fn a_winner_pattern_written_from_the_game_folder_still_matches_cases() -> Vec<&'static str>
    {
        return vec!["./data/handling.cfg", "/data/handling.cfg", ".\\data\\handling.cfg", "data/handling.cfg"];
    }