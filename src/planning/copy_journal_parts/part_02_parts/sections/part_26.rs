    #[test]
    fn a_pattern_ending_in_a_folder_separator_names_the_files_in_that_folder()
    {
        // `profile-skip p data/` was stored, but a pattern ending in `/`
        // matched no file, so the folder the user skipped was still copied.
        let skip = vec!["data/".to_string(), "Text\\".to_string()];
        assert!(should_skip_file(&skip, Path::new("data/handling.cfg")), "a file in the folder is skipped");
        assert!(should_skip_file(&skip, Path::new("modloader/m/data/maps/x.ipl")), "wherever a root places the folder");
        assert!(should_skip_file(&skip, Path::new("text/american.gxt")), "a backslash ends a folder too");
        assert!(!should_skip_file(&skip, Path::new("database.dat")), "a file named like the folder is not");
        assert!(is_winner_pattern_match("data/", "data/handling.cfg"), "a winner pattern names the folder's files too");
    }
