
    #[test]
    fn missing_non_optional_source_warns_without_blocking()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-source-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        // The library source is there; only the root's `files` folder is not.
        // A library source gone altogether blocks instead (see part_24).
        let source_root = state.join("library").join("gone").join("source");
        fs::create_dir_all(&source_root).expect("create fixture");
        let config_dir = state.join("mods").join("gone");
        fs::create_dir_all(&config_dir).expect("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"gone","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source_root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::write(
            profiles.join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).expect("preflight runs");
        assert!(!outcome.is_blocked());
        assert!(outcome
            .warnings
            .iter()
            .any(|line| line.contains("source is missing")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
