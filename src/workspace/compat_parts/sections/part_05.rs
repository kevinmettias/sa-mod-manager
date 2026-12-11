
    #[test]
    fn explain_queries_match_duplicated_runtime_names()
    {
        assert!(target_matches_query("modloader.asi", "modloader.asi"));
        assert!(target_matches_query("vorbisFile.dll", "vorbisfile.dll"));
        assert!(target_matches_query("plugins/d3d9.dll", "d3d9.dll"));
        assert!(!target_matches_query("vorbisFile.dll", "d3d9.dll"));
    }
