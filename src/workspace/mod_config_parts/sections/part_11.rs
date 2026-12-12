
    #[test]
    fn legacy_analysis_notes_are_replaced_on_reimport()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": [
                "readme dependency 82% [readme.requires] requires (readme.txt:5): dependency requirement: unknown target",
                "keep this hand note"
            ]
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["readme dry-run 97% [dry-run.readme-copy] install preview (readme.txt:5): will auto-propose: a -> b"]
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let notes: Vec<&str> = merged["notes"]
            .as_array()
            .fixture("notes")
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert!(
            notes.iter().any(|note| note.contains("will auto-propose")),
            "the fresh analysis note is kept: {notes:?}"
        );
        assert!(
            !notes.iter().any(|note| note.contains("stale") || note.contains("unknown target")),
            "a legacy analysis note is dropped: {notes:?}"
        );
        assert!(
            notes.contains(&"keep this hand note"),
            "a hand-written note survives: {notes:?}"
        );
    }
