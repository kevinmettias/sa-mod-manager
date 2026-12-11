
    #[test]
    fn eflc_variant_prefers_the_eflc_save_folder()
    {
        let candidates = ordered_save_candidates(Some(GameAdapterId::GtaIv), EflcPreference::Prefer);
        if candidates.is_empty()
        {
            // No USERPROFILE on this platform; nothing to order.
            return;
        }
        assert!(candidates[0]
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with("eflc"));
        let default = ordered_save_candidates(Some(GameAdapterId::GtaIv), EflcPreference::Ignore);
        assert!(default[0]
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("gta iv"));
    }
