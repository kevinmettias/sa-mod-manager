
    #[test]
    fn a_profile_root_setting_follows_its_root_or_is_reported()
    {
        // A profile keys its per-root settings by the root's exact source
        // spelling. An update that re-cased a root (`CLEO` -> `cleo`, one
        // folder on Windows) silently dropped the setting, and one that
        // renamed a root left it matching nothing, so a root the owner had
        // disabled was deployed again without a word.
        let roots = vec![ModInstallRootJson {
            source: "cleo".to_string(),
            target: "cleo".to_string(),
            kind: "cleo".to_string(),
            enabled: true,
            optional: false,
        }];
        let mut overrides = BTreeMap::new();
        overrides.insert(
            "CLEO".to_string(),
            ProfileRootOverride { enabled: Some(false), target: None },
        );
        assert!(
            crate::planning::effective_install_roots(&roots, &overrides).is_empty(),
            "the disabled root stays disabled whatever its case"
        );

        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-orphan-override-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let source = state.join("library").join("m").join("source");
        fs::create_dir_all(source.join("Optional").join("HD Textures")).fixture("create fixture");
        fs::write(source.join("Optional").join("HD Textures").join("a.txd"), b"x").fixture("write fixture");
        let config = state.join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "m", "package": "x",
                "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "Optional/HD Textures", "target": "modloader/hd", "kind": "modloader", "enabled": true, "optional": true}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        // The setting the owner made before the update renamed the root.
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "m", "enabled": true, "load_order": 100, "config": config.display().to_string(),
                          "root_overrides": {"Optional/HD": {"enabled": false}}}]
            })
            .to_string(),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(
            outcome.warnings.iter().any(|line| line.contains("Optional/HD")),
            "the orphaned setting is named: {:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
