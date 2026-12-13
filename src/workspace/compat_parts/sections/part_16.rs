
    /// The files the fixture writes: folder, name and bytes.
    const SAMPLE_HAZARD_FILES: [(&str, &str, &[u8]); 4] = [
        ("files", "Root.asi", b"asi"),
        ("files", "commandline.txt", b"-novsync"),
        ("script", "My.net.dll", b"dll"),
        ("upd", "update.rpf", b"rpf"),
    ];

    #[test]
    fn gta_v_content_hazards_are_reported()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-v-hazards-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source_root = state.join("library").join("v").join("source");
        for (dir, name, bytes) in SAMPLE_HAZARD_FILES
        {
            fs::create_dir_all(source_root.join(dir)).fixture("create fixture");
            fs::write(source_root.join(dir).join(name), bytes).fixture("write fixture");
        }
        let config_dir = state.join("mods").join("v");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"v","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":".","kind":"direct","enabled":true,"optional":false}},{{"source":"script","target":"scripts","kind":"scripts","enabled":true,"optional":false}},{{"source":"upd","target":"update","kind":"direct_managed","enabled":true,"optional":false}}]}}"#,
                source_root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"v","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let warnings = collect_gta_v_warnings(&root, "p").fixture("warnings");
        assert!(warnings.iter().any(|line| line.contains("ASI loader")));
        assert!(warnings.iter().any(|line| line.contains("ScriptHookV.dll")));
        assert!(warnings
            .iter()
            .any(|line| line.contains("ScriptHookVDotNet")));
        assert!(warnings.iter().any(|line| line.contains("update.rpf")));
        assert!(warnings.iter().any(|line| line.contains("commandline.txt")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_script_loader_the_profile_deploys_is_not_reported_missing()
    {
        // The loader checks looked only at the game folder between runs, and
        // a run's files are rolled back afterwards, so a ScriptHook loader
        // imported as a mod was always "missing": a warning enabling the
        // loader mod could never clear.
        let gta_v = loader_profile(
            "v",
            &[("hook", "ScriptHookV.dll", "."), ("hook", "ScriptHookVDotNet.asi", "."), ("script", "My.net.dll", "scripts")],
        );
        let warnings = collect_gta_v_warnings(&gta_v, "p").fixture("warnings");
        assert!(
            !warnings.iter().any(|line| line.contains("ScriptHookV.dll is missing") || line.contains("ScriptHookVDotNet.asi is not")),
            "{warnings:?}"
        );
        fs::remove_dir_all(&gta_v).fixture("remove fixture");

        let gta_iv = loader_profile(
            "iv",
            &[("hook", "ScriptHook.dll", "."), ("plugin", "ScriptHookDotNet.asi", "plugins"), ("script", "My.net.dll", "scripts")],
        );
        let warnings = collect_gta_iv_warnings(&gta_iv, "p").fixture("warnings");
        assert!(
            !warnings.iter().any(|line| line.contains("ScriptHookDotNet.asi is not") || line.contains("ScriptHook.dll is missing")),
            "{warnings:?}"
        );
        fs::remove_dir_all(&gta_iv).fixture("remove fixture");
    }

    const SAMPLE_LOAD_ORDER: i32 = 100;
    /// A profile `p` with one mod `m` whose roots copy each `(folder, file)`
    /// from its library source to the given game target.
    fn loader_profile(name: &str, files: &[(&str, &str, &str)]) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-loader-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source_root = state.join("library").join("m").join("source");
        let mut roots = Vec::new();
        for (folder, file, target) in files
        {
            fs::create_dir_all(source_root.join(folder)).fixture("create fixture");
            fs::write(source_root.join(folder).join(file), b"x").fixture("write fixture");
            roots.push(serde_json::json!({"source": folder, "target": target, "kind": "direct", "enabled": true, "optional": false}));
        }
        roots.dedup();
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("create fixture");
        fs::write(
            &config_path,
            serde_json::json!({"version": 1, "id": "m", "package": "x", "source_root": source_root, "enabled": true, "install_roots": roots}).to_string(),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({"version": 1, "name": "p", "mods": [{"id": "m", "enabled": true, "load_order": SAMPLE_LOAD_ORDER, "config": config_path}]}).to_string(),
        )
        .fixture("write fixture");
        return root;
    }
