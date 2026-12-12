    #[test]
    fn a_winner_pattern_written_from_the_game_folder_still_matches()
    {
        // A `winners` pattern is a path relative to the game folder, and one
        // typed as such (`./data/handling.cfg`, `/data/handling.cfg`,
        // `.\\data\\handling.cfg`) is stored as typed. The matcher compared it
        // with `data/handling.cfg` literally, so the override never applied
        // and the run copied whichever mod loaded last. `skip_files` patterns
        // already drop that prefix.
        for pattern in ["./data/handling.cfg", "/data/handling.cfg", ".\\data\\handling.cfg", "data/handling.cfg"]
        {
            assert!(winner_pattern_matches(pattern, "data/handling.cfg"), "{pattern}");
            assert!(!winner_pattern_matches(pattern, "data/other.cfg"), "{pattern}");
        }
        assert!(winner_pattern_matches("./*.cfg", "handling.cfg"));
    }
