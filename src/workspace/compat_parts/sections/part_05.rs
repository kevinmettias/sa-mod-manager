
    #[test]
    fn explain_queries_match_duplicated_runtime_names()
    {
        assert!(is_target_query_match("modloader.asi", "modloader.asi"));
        assert!(is_target_query_match("vorbisFile.dll", "vorbisfile.dll"));
        assert!(is_target_query_match("plugins/d3d9.dll", "d3d9.dll"));
        assert!(!is_target_query_match("vorbisFile.dll", "d3d9.dll"));
    }
