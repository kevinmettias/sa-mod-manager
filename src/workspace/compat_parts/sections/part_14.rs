
    #[test]
    fn a_lone_reference_is_not_an_identical_conflict()
    {
        let reference = ProviderDifference {
            mod_id: "only".to_string(),
            role: "winner".to_string(),
            source: None,
            comparison: "reference".to_string(),
            winner_lines: Vec::new(),
            loser_lines: Vec::new(),
        };
        assert!(!is_all_copies_identical(&[reference]));
        assert!(!is_all_copies_identical(&[]));
    }
