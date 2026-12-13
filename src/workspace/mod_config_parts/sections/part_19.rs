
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
            r#"{"version":1,"id":"review_mod","shape":"direct-game-tree","review":"needs-review","install_roots":[{"source":"data","target":"data","kind":"direct-managed"}],"notes":["keep me"]}"#,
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

    /// Mods with no enabled install root, by id and their extra config fields.
    const SAMPLE_UNINSTALLABLE_CASES: [(&str, &str); 3] = [
        ("no_roots", r#""install_roots":[],"manual_payloads":[{"path":"videos","tool":"manual placement","reason":"r"}]"#),
        ("all_disabled", r#""install_roots":[{"source":"data","target":"data","enabled":false}]"#),
        ("roots_missing", r#""notes":[]"#),
    ];

    #[test]
    fn a_mod_that_installs_nothing_cannot_be_approved()
    {
        // Approved mods with no install root sat enabled in live profiles as
        // silent no-ops; approval must not be able to say they are ready.
        let root = test_root("approve_installs_nothing");
        let mods = state_directory(&root).join("mods");
        for (id, fields) in SAMPLE_UNINSTALLABLE_CASES
        {
            let config_path = mods.join(id).join("mod.json");
            fs::create_dir_all(mods.join(id)).fixture("create mod folder");
            let original = format!(r#"{{"version":1,"id":"{id}","review":"auto",{fields}}}"#);
            fs::write(&config_path, &original).fixture("write mod config");

            let error = set_mod_config_review(&root, id, "approved")
                .expect_err("a mod that installs nothing is not approvable");
            assert!(error.to_string().contains("install nothing"), "{id}: {error}");
            assert_eq!(
                fs::read_to_string(&config_path).fixture("read mod config"),
                original,
                "{id}: a refused approval leaves the config untouched"
            );
            set_mod_config_review(&root, id, "needs-review")
                .fixture("other review states stay available");
        }
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
