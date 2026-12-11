
    #[test]
    fn conflict_summary_counts_wins_and_losses_per_mod()
    {
        let conflict = |winner: &str, providers: &[&str]| ProfileConflict {
            target: "modloader/shared/settings.ini".to_string(),
            providers: providers.iter().map(|id| id.to_string()).collect(),
            winner: winner.to_string(),
            winner_override: None,
            protected: None,
            documentation: false,
            mergeable: false,
        };
        let overridden = |winner: &str, providers: &[&str]| ProfileConflict {
            winner_override: Some(winner.to_string()),
            ..conflict(winner, providers)
        };
        let summary = summarize_conflicts(&[
            conflict("a", &["a", "b"]),
            conflict("a", &["b", "a"]),
            conflict("", &["a", "b"]),
        ]);

        assert_eq!(summary.len(), SAMPLE_FILE_COUNT);
        // The mod that only loses sorts first: it is the ordering candidate.
        assert_eq!(summary[0].mod_id, "b");
        assert_eq!(summary[0].wins, 0);
        assert_eq!(summary[0].losses, SAMPLE_FILE_COUNT);
        assert_eq!(summary[0].undecided, 1);
        assert_eq!(summary[1].mod_id, "a");
        assert_eq!(summary[1].wins, SAMPLE_FILE_COUNT);
        assert_eq!(summary[1].losses, 0);
        assert_eq!(summary[1].undecided, 1);

        let pairs = summarize_conflict_pairs(&[
            conflict("a", &["a", "b"]),
            conflict("a", &["b", "a"]),
            conflict("c", &["a", "b", "c"]),
            conflict("", &["a", "b"]),
        ]);
        assert_eq!(pairs.len(), SAMPLE_PAIR_COUNT);
        assert_eq!(pairs[0].winner, "a");
        assert_eq!(pairs[0].loser, "b");
        assert_eq!(pairs[0].files, SAMPLE_FILE_COUNT);
        assert_eq!(pairs[1].winner, "c");
        assert_eq!(pairs[1].loser, "a");
        assert_eq!(pairs[1].files, 1);

        // A target fixed by a `winners` override cannot be flipped by order, so
        // it is not counted in a pair; it still counts in the mod wins/losses.
        let pairs = summarize_conflict_pairs(&[
            conflict("a", &["a", "b"]),
            conflict("a", &["b", "a"]),
            overridden("b", &["a", "b"]),
        ]);
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].files, SAMPLE_FILE_COUNT);
        let summary = summarize_conflicts(&[overridden("b", &["a", "b"])]);
        assert_eq!(summary[0].mod_id, "a");
        assert_eq!(summary[0].losses, 1);
        assert_eq!(summary[1].mod_id, "b");
        assert_eq!(summary[1].wins, 1);
    }
