
    #[test]
    fn winner_overrides_decide_the_reported_winner()
    {
        let providers = vec!["earlier".to_string(), "later".to_string()];
        assert_eq!(
            pick_effective_winner(&providers, &[]).as_deref(),
            Some("later")
        );
        assert_eq!(
            pick_effective_winner(&providers, &["earlier".to_string()]).as_deref(),
            Some("earlier")
        );
        // Provider spelling wins over the override's casing.
        assert_eq!(
            pick_effective_winner(&providers, &["EARLIER".to_string()]).as_deref(),
            Some("earlier")
        );
        // A claim by a mod that does not provide the target decides nothing,
        // as in a run: load order picks the winner.
        assert_eq!(
            pick_effective_winner(&providers, &["missing".to_string()]).as_deref(),
            Some("later")
        );
        assert_eq!(
            pick_effective_winner(&providers, &["missing".to_string(), "earlier".to_string()])
                .as_deref(),
            Some("earlier"),
            "only the providing claim counts"
        );
        // Two providers claimed by disagreeing patterns suppress each other.
        assert_eq!(
            pick_effective_winner(
                &providers,
                &["earlier".to_string(), "later".to_string()]
            ),
            None
        );
    }
