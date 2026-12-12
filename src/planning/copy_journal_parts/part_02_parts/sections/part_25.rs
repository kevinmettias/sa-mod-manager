    #[test]
    fn skip_and_winner_patterns_fold_case_as_the_file_system_does()
    {
        // NTFS folds case beyond ASCII, and the run and content index fold
        // destinations the same way. Patterns were lowered ASCII-only, so a
        // skip or winner typed as `ДАННЫЕ/*` missed `данные/x.dat`: the file
        // the user skipped was copied, and the winner they named lost.
        let skip = vec!["ДАННЫЕ/*".to_string()];
        assert!(should_skip_file(&skip, Path::new("данные/x.dat")), "a skip in another case holds the file back");
        assert!(is_winner_pattern_match("МАШИНА.dff", "models/машина.dff"), "a winner in another case names the file");
        assert!(!should_skip_file(&skip, Path::new("другое/x.dat")), "another folder is not skipped");
    }
