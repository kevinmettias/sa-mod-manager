    #[test]
    fn a_plugin_imported_for_cleo_5_on_a_cleo_4_game_is_named()
    {
        // A mod imported before plugins followed the installed CLEO keeps its
        // `CLEO/cleo_plugins` root. On a CLEO 4 game nothing loads from
        // there, and a run deployed it without a word.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-cleo4-plugin-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("CLEO.asi"), b"cleo4").fixture("write fixture");
        fs::create_dir_all(root.join("CLEO")).fixture("create fixture");
        let source = state.join("library").join("ini").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join("IniFiles.cleo"), b"plugin").fixture("write fixture");
        let config = state.join("mods").join("ini").join("mod.json");
        fs::create_dir_all(state.join("mods").join("ini")).fixture("create fixture");
        let document = serde_json::json!({
            "version": 1, "id": "ini", "package": "x", "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": "IniFiles.cleo", "target": "CLEO/cleo_plugins", "kind": "cleo_plugins", "enabled": true, "optional": false}]
        });
        fs::write(&config, document.to_string()).fixture("write fixture");
        let profile = serde_json::json!({"version": 1, "name": "p", "mods": [{"id": "ini", "enabled": true, "config": config.display().to_string()}]});
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");

        let named = report
            .warnings
            .iter()
            .any(|warning| warning.contains("CLEO 4") && warning.contains("profile-root-target p ini IniFiles.cleo CLEO"));
        assert!(named, "{:?}", report.warnings);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
