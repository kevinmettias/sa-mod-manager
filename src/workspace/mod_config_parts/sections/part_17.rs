
    #[test]
    fn refresh_roots_adopts_fresh_notes_outright()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["analysis", "hand-written"],
            "generated_notes": ["analysis"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "notes": ["fresh analysis"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Refresh).value;
        assert_eq!(merged["notes"], serde_json::json!(["fresh analysis"]));
    }
