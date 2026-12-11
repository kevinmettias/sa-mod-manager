
    #[test]
    fn reimport_adopts_new_detected_options_and_keeps_manual_ones()
    {
        let existing = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["MyHandPickedOption"],
            "install_roots": []
        });
        let generated = serde_json::json!({
            "version": 1,
            "id": "mod",
            "available_options": ["720p", "1080p"],
            "install_roots": []
        });
        let merged = merge_mod_config(&existing, generated, RootRefresh::Keep).value;
        let options = merged["available_options"].as_array().expect("options array");
        assert!(options.contains(&serde_json::json!("720p")));
        assert!(options.contains(&serde_json::json!("MyHandPickedOption")));
    }
