
    #[test]
    fn save_candidates_are_deduplicated()
    {
        let candidates = ordered_save_candidates(Some(GameAdapterId::GtaV), EflcPreference::Ignore);
        if candidates.is_empty()
        {
            return;
        }
        let mut unique: Vec<String> = candidates
            .iter()
            .map(|path| {
                path.to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase()
            })
            .collect();
        let total = unique.len();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), total, "duplicate candidate paths");
    }
