    #[test]
    fn an_asi_the_loader_would_load_twice_is_reported()
    {
        // The ASI loader loads plugins from the game folder, scripts/ and
        // plugins/, and ModLoader from its mod folders. A run putting
        // SilentPatchSA.asi in the game folder beside the copy the owner keeps
        // in scripts/ had it loaded twice, the classic crash at start-up, and
        // preflight said nothing. A copy the run replaces in place is one copy.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-duplicate-asi-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let source = state.join("library").join("patch").join("source");
        fs::create_dir_all(source.join("Patch")).fixture("create fixture");
        fs::write(source.join("Patch").join("SilentPatchSA.asi"), b"asi").fixture("write fixture");
        let config = state.join("mods").join("patch").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1, "id": "patch", "package": "x",
                "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": "Patch", "target": ".", "kind": "asi", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1, "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "patch", "enabled": true, "load_order": 100, "config": config.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::create_dir_all(root.join("scripts")).fixture("create fixture");
        fs::write(root.join("scripts").join("SilentPatchSA.asi"), b"owner").fixture("write fixture");
        let twice = |outcome: &PreflightOutcome| {
            return outcome
                .warnings
                .iter()
                .any(|line| line.to_ascii_lowercase().contains("silentpatchsa.asi") && line.contains("scripts/"));
        };

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(twice(&outcome), "the second copy is named: {:?}", outcome.warnings);

        fs::remove_file(root.join("scripts").join("SilentPatchSA.asi")).fixture("remove the owner's copy");
        fs::write(root.join("SilentPatchSA.asi"), b"owner").fixture("write fixture");
        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(
            !outcome.warnings.iter().any(|line| line.contains("loads twice")),
            "a copy the run replaces in place is one copy: {:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
