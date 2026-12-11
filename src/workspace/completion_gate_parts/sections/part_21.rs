
    #[test]
    fn capped_evidence_counts_what_it_leaves_out()
    {
        let entries = (1..=SAMPLE_ENTRY_COUNT).map(|n| format!("entry {n}")).collect();
        let capped = capped_evidence(entries, EVIDENCE_LIMIT, "entry(s)");
        assert_eq!(capped.len(), EVIDENCE_LIMIT + 1);
        assert_eq!(capped[EVIDENCE_LIMIT - 1], "entry 5");
        assert_eq!(capped[EVIDENCE_LIMIT], "… 2 more entry(s)");
        assert_eq!(
            capped_evidence(vec!["only".to_string()], EVIDENCE_LIMIT, "entry(s)"),
            vec!["only".to_string()],
            "a list shorter than the limit gains no note"
        );
    }
