
    #[test]
    fn reimport_replaces_planner_options_but_keeps_hand_edits()
    {
        // The old options still match the planner snapshot, so the fresh
        // detection replaces them and the stale value is dropped.
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["Old tier"],
            "generated_options": ["Old tier"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["New tier"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        assert_eq!(
            merged["available_options"],
            serde_json::json!(["New tier"])
        );

        // A hand-added option is not in the snapshot, so it is kept.
        let edited = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["Old tier", "My pick"],
            "generated_options": ["Old tier"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["New tier"],
            "install_roots": []
        });
        let merged = merge_mod_config(&edited, generated, RootRefresh::Keep).value;
        let options = merged["available_options"].as_array().expect("options array");
        assert!(options.contains(&serde_json::json!("New tier")));
        assert!(options.contains(&serde_json::json!("My pick")));
    }
