
    #[test]
    fn legacy_notes_without_a_snapshot_are_unioned()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["my hand-written note"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["readme insight from analysis"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let notes = merged["notes"].as_array().fixture("notes array");
        assert!(notes.contains(&serde_json::json!("readme insight from analysis")));
        assert!(notes.contains(&serde_json::json!("my hand-written note")));
    }
