
    #[test]
    fn step_summary_reports_decided_and_suggested_counts()
    {
        let report = StepSuggestionReport {
            profile: "p".to_string(),
            shared: SAMPLE_SHARED,
            undecided: SAMPLE_UNDECIDED,
            suggestions: vec![
                StepSuggestion {
                    target: "update/update.rpf::one".to_string(),
                    providers: vec!["a".to_string(), "b".to_string()],
                    suggested: "b".to_string(),
                },
                StepSuggestion {
                    target: "update/update.rpf::two".to_string(),
                    providers: vec!["a".to_string(), "b".to_string()],
                    suggested: "b".to_string(),
                },
                StepSuggestion {
                    target: "update/update.rpf::three".to_string(),
                    providers: vec!["c".to_string(), "d".to_string()],
                    suggested: "c".to_string(),
                },
            ],
        };
        let summary = summarize_step_suggestions(&report);
        assert_eq!(summary.shared, SAMPLE_SHARED);
        assert_eq!(summary.decided, 1);
        assert_eq!(summary.undecided, SAMPLE_UNDECIDED);
        assert_eq!(summary.suggested_providers.len(), SAMPLE_FILE_COUNT);
        assert_eq!(summary.suggested_providers[0].mod_id, "b");
        assert_eq!(summary.suggested_providers[0].targets, SAMPLE_FILE_COUNT);
        assert_eq!(summary.suggested_providers[1].mod_id, "c");
        assert_eq!(summary.suggested_providers[1].targets, 1);
    }
