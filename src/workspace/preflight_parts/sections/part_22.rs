    #[test]
    fn plugins_on_a_game_without_an_asi_loader_are_reported()
    {
        // No .asi loads without an ASI loader, ModLoader and CLEO included. A
        // profile deploying SilentPatchSA.asi onto a game that has only its
        // own vorbisFile.dll passed preflight without a word, and the plugin
        // never loaded.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-asi-loader-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("vorbisFile.dll"), b"the game's own").fixture("write fixture");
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
        let loader_missing = |outcome: &PreflightOutcome| {
            return outcome.warnings.iter().any(|line| line.contains("no ASI loader"));
        };

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(loader_missing(&outcome), "the missing loader is named: {:?}", outcome.warnings);

        // Silent's ASI loader keeps the game's library as vorbisHooked.dll.
        fs::write(root.join("vorbisHooked.dll"), b"the game's own").fixture("write fixture");
        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(!loader_missing(&outcome), "an installed loader is enough: {:?}", outcome.warnings);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
