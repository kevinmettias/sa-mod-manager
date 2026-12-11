
    #[test]
    fn readme_conflict_instructions_become_entries()
    {
        let conflict = |text: &str, line: usize| ReadmeInstruction {
            source_readme: "Incompatible Mods.txt".to_string(),
            line_number: line,
            action: ReadmeAction::Conflict,
            source: None,
            target: None,
            confidence: SAMPLE_CONFIDENCE,
            text: text.to_string(),
            normalized_text: text.to_ascii_lowercase(),
            confidence_reasons: Vec::new(),
        };
        let entries = readme_conflict_entries(&[
            conflict("-DXVK, DxWrapper", SAMPLE_CONFLICT_LINE),
            conflict("-DXVK, DxWrapper", SAMPLE_CONFLICT_LINE),
            conflict("These mods are not compatible", 1),
        ]);
        assert_eq!(entries.len(), SAMPLE_ENTRY_COUNT);
        assert_eq!(entries[0].text, "-DXVK, DxWrapper");
        assert!(entries[0].evidence.contains("line 2"));
        assert_eq!(entries[1].text, "These mods are not compatible");
    }
