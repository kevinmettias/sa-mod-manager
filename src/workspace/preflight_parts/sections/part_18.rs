
    #[test]
    fn a_root_the_run_would_refuse_blocks_the_run_before_any_copy()
    {
        // A run refuses a root whose source or target leaves its folder, but
        // only once it reaches that root: everything before it was copied and
        // then rolled back. Preflight skipped such a root without a word.
        // Like an unreadable mod.json, it now blocks the run up front.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-unsafe-root-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let source = state.join("library").join("m").join("source");
        fs::create_dir_all(source.join("files")).fixture("create fixture");
        fs::write(source.join("files").join("a.cs"), b"x").fixture("write fixture");
        let config_dir = state.join("mods").join("m");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": "m",
                "package": "x",
                "source_root": source.display().to_string(),
                "enabled": true,
                "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        // A target override saved before targets were checked when set.
        fs::write(
            profiles.join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": [{
                    "id": "m",
                    "enabled": true,
                    // literal: allow: the fixture value is the specimen under judgment
                    "load_order": 100,
                    "config": config_path.display().to_string(),
                    "root_overrides": {"files": {"target": "../outside"}}
                }]
            })
            .to_string(),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight runs");
        assert!(outcome.is_blocked(), "{:?}", outcome.warnings);
        assert!(
            outcome.blockers.iter().any(|line| line.contains("../outside")),
            "{:?}",
            outcome.blockers
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
