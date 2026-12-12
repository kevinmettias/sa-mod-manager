
    #[test]
    fn a_root_the_user_added_survives_a_reimport()
    {
        // The UI turns an accepted readme proposal into a root of the mod's
        // config. The planner never generated it, so it is not in the
        // snapshot; a re-import or an update rebuilt the roots from the
        // planner alone and the file the user asked for stopped deploying.
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo",
                 "enabled": true, "optional": false},
                {"source": "extras/maps", "target": "data/maps", "kind": "direct_managed",
                 "enabled": true, "optional": false}
            ],
            "generated_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
            ]
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo",
                 "enabled": true, "optional": false}
            ],
            "generated_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
            ]
        });
        let merging = merge_mod_config(&existing, generated.clone(), RootRefresh::Keep);
        let roots = merging.value["install_roots"].as_array().fixture("roots").clone();
        assert_eq!(roots.len(), 2, "the added root is kept: {roots:?}");
        assert_eq!(roots[1]["source"], serde_json::json!("extras/maps"));
        assert_eq!(roots[1]["target"], serde_json::json!("data/maps"));
        assert!(
            merging.notes.iter().any(|note| note.contains("extras/maps")),
            "keeping it is reported: {:?}",
            merging.notes
        );
        assert_eq!(
            merging.value["generated_roots"].as_array().fixture("snapshot").len(),
            1,
            "it stays out of the planner's snapshot, so it stays the user's"
        );

        let refreshed = merge_mod_config(&existing, generated, RootRefresh::Refresh);
        assert_eq!(
            refreshed.value["install_roots"].as_array().fixture("roots").len(),
            1,
            "--refresh-roots adopts the planner's set, as its preview says"
        );
    }

    #[test]
    fn a_second_root_from_one_source_does_not_move_the_planners_root()
    {
        // Roots were matched by source alone and the last one with a source
        // won, so a root the user added from a folder the planner also
        // deploys was merged into the planner's root: its target replaced
        // the planner's and the planner's own destination was lost.
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "data", "target": "data", "kind": "direct_managed",
                 "enabled": true, "optional": false},
                {"source": "data", "target": "data/maps", "kind": "direct_managed",
                 "enabled": true, "optional": false}
            ],
            "generated_roots": [
                {"source": "data", "target": "data", "kind": "direct_managed"}
            ]
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "data", "target": "data", "kind": "direct_managed",
                 "enabled": true, "optional": false}
            ],
            "generated_roots": [
                {"source": "data", "target": "data", "kind": "direct_managed"}
            ]
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let targets: Vec<String> = merged["install_roots"]
            .as_array()
            .fixture("roots")
            .iter()
            .map(|root| root["target"].as_str().fixture("target").to_string())
            .collect();
        assert_eq!(targets, vec!["data".to_string(), "data/maps".to_string()]);
    }

    #[test]
    fn a_root_setting_survives_an_update_that_respells_its_folder()
    {
        // The game folder ignores case, and so does a profile's root
        // override; the config's own root settings were matched by exact
        // spelling, so a release that ships `Cleo` where the last one had
        // `CLEO` turned a root the user had switched off back on.
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo",
                 "enabled": false, "optional": false}
            ],
            "generated_roots": [
                {"source": "CLEO", "target": "CLEO", "kind": "cleo"}
            ]
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "install_roots": [
                {"source": "Cleo", "target": "Cleo", "kind": "cleo",
                 "enabled": true, "optional": false}
            ],
            "generated_roots": [
                {"source": "Cleo", "target": "Cleo", "kind": "cleo"}
            ]
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let roots = merged["install_roots"].as_array().fixture("roots");
        assert_eq!(roots.len(), 1, "one root, not the old spelling beside the new: {roots:?}");
        assert_eq!(roots[0]["source"], serde_json::json!("Cleo"), "the source is spelled as the package has it");
        assert_eq!(roots[0]["enabled"], serde_json::json!(false), "the user's choice carries over");
    }
