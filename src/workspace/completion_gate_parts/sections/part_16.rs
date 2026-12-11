
    #[test]
    fn undecided_external_steps_are_named_with_a_suggestion()
    {
        let suggestion = crate::workspace::compat::StepSuggestion {
            target: "vehicles.rpf::common/data/vehicles.ide".to_string(),
            providers: vec!["a".to_string(), "b".to_string()],
            suggested: "b".to_string(),
        };
        let evidence = step_suggestion_evidence(&[suggestion], EVIDENCE_LIMIT);
        assert_eq!(evidence.len(), 1);
        assert!(
            evidence[0].contains("vehicles.rpf::common/data/vehicles.ide"),
            "the target is named: {evidence:?}"
        );
        assert!(
            evidence[0].contains("providers: a, b") && evidence[0].contains("suggested: b"),
            "the providers and the load-order suggestion are named: {evidence:?}"
        );
        assert_eq!(
            step_suggestion_evidence(&[], EVIDENCE_LIMIT),
            Vec::<String>::new(),
            "a decided profile adds no external-step lines"
        );
    }
