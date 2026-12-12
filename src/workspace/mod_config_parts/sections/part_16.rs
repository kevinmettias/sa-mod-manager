
    #[test]
    fn reimport_drops_stale_analysis_notes_and_keeps_hand_notes()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["fresh analysis", "stale analysis", "my hand-written note"],
            "generated_notes": ["fresh analysis", "stale analysis"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["fresh analysis"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let notes = merged["notes"].as_array().fixture("notes array");
        assert!(notes.contains(&serde_json::json!("fresh analysis")));
        assert!(notes.contains(&serde_json::json!("my hand-written note")));
        assert!(
            !notes.contains(&serde_json::json!("stale analysis")),
            "a note the last snapshot produced is replaced by the fresh analysis"
        );
    }
