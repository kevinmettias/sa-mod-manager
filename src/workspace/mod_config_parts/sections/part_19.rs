
    #[test]
    fn set_review_updates_only_review_and_preserves_fields()
    {
        let root = test_root("set_review_preserves");
        let config_path = state_directory(&root)
            .join("mods")
            .join("review_mod")
            .join("mod.json");
        fs::create_dir_all(config_path.parent().expect("config has a parent"))
            .expect("the test fixture is created before this assertion reads it");
        fs::write(
            &config_path,
            r#"{"version":1,"id":"review_mod","shape":"direct-game-tree","review":"needs-review","install_roots":[],"notes":["keep me"]}"#,
        )
        .expect("the test fixture is created before this assertion reads it");

        set_mod_config_review(&root, "review_mod", "approved")
            .expect("the test fixture is created before this assertion reads it");
        let value: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&config_path)
                .expect("the test fixture is created before this assertion reads it"),
        )
        .expect("the test fixture is created before this assertion reads it");
        assert_eq!(value.get("review").and_then(serde_json::Value::as_str), Some("approved"));
        assert_eq!(
            value.get("shape").and_then(serde_json::Value::as_str),
            Some("direct-game-tree")
        );
        assert_eq!(value.get("notes").and_then(serde_json::Value::as_array).map(Vec::len), Some(1));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
