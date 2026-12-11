
    #[test]
    fn skip_patterns_match_names_paths_and_wildcards()
    {
        let patterns = vec![
            "script.cs".to_string(),
            "CLEO/optional/*".to_string(),
            "*.ini".to_string(),
        ];
        assert!(should_skip_file(&patterns, Path::new("CLEO/script.cs")));
        assert!(should_skip_file(&patterns, Path::new("CLEO/optional/extra.cs")));
        assert!(should_skip_file(&patterns, Path::new("data/config.ini")));
        assert!(!should_skip_file(&patterns, Path::new("data/handling.cfg")));
        assert!(!should_skip_file(&patterns, Path::new("CLEO/scripts/other.cs")));
    }
