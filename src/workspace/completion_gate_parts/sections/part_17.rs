
    #[test]
    fn cross_kind_collisions_name_the_copier_and_the_step_writer()
    {
        let collision = crate::workspace::compat::CrossKindCollision {
            target: "enbseries.ini".to_string(),
            copies: vec!["presets".to_string()],
            steps: vec!["quantv".to_string()],
            chosen: None,
        };
        let evidence = cross_kind_evidence(&[collision], EVIDENCE_LIMIT);
        assert_eq!(evidence.len(), 1);
        assert!(evidence[0].contains("enbseries.ini"), "{evidence:?}");
        assert!(evidence[0].contains("copied: presets"), "{evidence:?}");
        assert!(evidence[0].contains("step: quantv"), "{evidence:?}");
    }
