
    #[test]
    fn reimport_preserves_user_fields_and_root_edits()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "shape": "cleo-package",
            "review": "approved",
            "enabled": false,
            "custom_field": "keep me",
            "install_roots": [{
                "source": "files/CLEO",
                "target": "CLEO_custom",
                "kind": "cleo",
                "enabled": false,
                "optional": true
            }]
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "shape": "cleo-package",
            "review": "auto",
            "enabled": true,
            "install_roots": [{
                "source": "files/CLEO",
                "target": "CLEO",
                "kind": "cleo",
                "enabled": true,
                "optional": false
            }],
            "notes": ["fresh analysis"]
        });
        let merging = merge_mod_config(&existing, generated, RootRefresh::Keep);
        let merged = merging.value;
        let notes = merging.notes;
        assert_eq!(merged.get("review").and_then(serde_json::Value::as_str), Some("approved"));
        assert_eq!(merged.get("enabled").and_then(serde_json::Value::as_bool), Some(false));
        assert_eq!(
            merged.get("custom_field").and_then(serde_json::Value::as_str),
            Some("keep me")
        );
        let root = &merged["install_roots"][0];
        assert_eq!(root.get("target").and_then(serde_json::Value::as_str), Some("CLEO_custom"));
        assert_eq!(root.get("enabled").and_then(serde_json::Value::as_bool), Some(false));
        assert!(!notes.is_empty(), "preserved changes are reported");
    }
