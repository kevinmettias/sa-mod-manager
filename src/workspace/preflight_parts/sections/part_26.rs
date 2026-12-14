    #[test]
    fn the_missing_asi_loader_warning_agrees_with_what_it_names()
    {
        // With one thing needing an ASI loader the warning read "ModLoader
        // need an ASI loader".
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-asi-loader-verb-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let write_mod = |id: &str, file: &str, target: &str, kind: &str| {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(&source).fixture("create fixture");
            fs::write(source.join(file), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": target, "kind": kind, "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            return serde_json::json!({"id": id, "enabled": true, "config": config.display().to_string()});
        };
        let car = write_mod("car", "car.dff", "modloader/car", "modloader");
        let plugin = write_mod("plugin", "plugin.asi", ".", "asi");
        let warning_for = |mods: Vec<serde_json::Value>| {
            let profile = serde_json::json!({"version": 1, "name": "p", "mods": mods});
            fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write fixture");
            let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
            return report.warnings.into_iter().find(|warning| warning.contains("an ASI loader, but")).unwrap_or_default();
        };

        let one = warning_for(vec![car.clone()]);
        assert!(one.starts_with("ModLoader needs an ASI loader"), "{one}");
        let two = warning_for(vec![car, plugin]);
        assert!(two.contains(" need an ASI loader"), "{two}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
