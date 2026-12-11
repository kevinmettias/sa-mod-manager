
    #[test]
    fn review_resets_when_shape_changes()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "shape": "cleo-package",
            "review": "approved",
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "shape": "direct-game-tree",
            "review": "needs-review",
            "install_roots": []
        });
        let merging = merge_mod_config(&existing, generated, RootRefresh::Keep);
        let merged = merging.value;
        let notes = merging.notes;
        assert_eq!(
            merged.get("review").and_then(serde_json::Value::as_str),
            Some("needs-review")
        );
        assert!(notes.iter().any(|note| note.contains("shape changed")));
    }
