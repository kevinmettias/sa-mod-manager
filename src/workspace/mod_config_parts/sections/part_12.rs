
    #[test]
    fn reimport_refreshes_planner_owned_roots_but_keeps_hand_edits()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo",
                 "enabled": true, "optional": false},
                {"source": "models", "target": "models/custom", "kind": "direct_managed",
                 "enabled": true, "optional": false}
            ],
            "generated_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo"},
                {"source": "models", "target": "models", "kind": "direct_managed"}
            ]
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "CLEO", "target": "CLEO/cleo_plugins", "kind": "cleo_plugin"},
                {"source": "models", "target": "models", "kind": "direct_managed"}
            ],
            "generated_roots": [
                {"source": "CLEO", "target": "CLEO/cleo_plugins", "kind": "cleo_plugin"},
                {"source": "models", "target": "models", "kind": "direct_managed"}
            ]
        });
        let merging = merge_mod_config(&existing, generated, RootRefresh::Keep);
        let merged = merging.value;
        let notes = merging.notes;
        assert_eq!(
            merged["install_roots"][0]["target"],
            serde_json::json!("CLEO/cleo_plugins"),
            "a planner-owned root adopts the corrected routing"
        );
        assert_eq!(
            merged["install_roots"][1]["target"],
            serde_json::json!("models/custom"),
            "a hand-edited root stays where the user put it"
        );
        assert!(
            notes.iter().any(|note| note.contains("refreshed by the planner")),
            "the refresh is reported"
        );
    }
