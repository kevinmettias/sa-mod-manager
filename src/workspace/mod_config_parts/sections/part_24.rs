
    #[test]
    fn readme_load_after_instructions_become_order_entries()
    {
        let instruction = ReadmeInstruction {
            source_readme: "Readme.txt".to_string(),
            line_number: SAMPLE_FIRST_LINE,
            action: ReadmeAction::LoadAfter,
            source: None,
            target: Some("Proper Fixes".to_string()),
            confidence: SAMPLE_CONFIDENCE,
            text: "Load after Proper Fixes.".to_string(),
            normalized_text: "load after proper fixes.".to_string(),
            confidence_reasons: Vec::new(),
        };
        let required = ReadmeInstruction {
            source_readme: "Readme.txt".to_string(),
            line_number: SAMPLE_SECOND_LINE,
            action: ReadmeAction::Requires,
            source: None,
            target: Some("CLEO".to_string()),
            confidence: SAMPLE_CONFIDENCE,
            text: "Requires CLEO.".to_string(),
            normalized_text: "requires cleo.".to_string(),
            confidence_reasons: Vec::new(),
        };
        let before = ReadmeInstruction {
            source_readme: "Readme.txt".to_string(),
            line_number: SAMPLE_THIRD_LINE,
            action: ReadmeAction::LoadBefore,
            source: None,
            target: Some("Overlay Loader".to_string()),
            confidence: SAMPLE_CONFIDENCE,
            text: "Load before Overlay Loader.".to_string(),
            normalized_text: "load before overlay loader.".to_string(),
            confidence_reasons: Vec::new(),
        };
        let entries = readme_order_entries(&[instruction, required, before]);
        assert_eq!(entries.len(), SAMPLE_ENTRY_COUNT);
        assert_eq!(entries[0].kind, "after");
        assert_eq!(entries[0].target, "Proper Fixes");
        assert!(entries[0].evidence.contains("line 7"));
        assert_eq!(entries[1].kind, "before");
        assert_eq!(entries[1].target, "Overlay Loader");
        assert!(entries[1].evidence.contains("line 11"));
    }
