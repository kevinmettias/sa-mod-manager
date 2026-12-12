
    #[test]
    fn gta_iv_content_hazards_are_reported()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-iv-hazards-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source_root = state.join("library").join("iv").join("source");
        fs::create_dir_all(source_root.join("files")).fixture("create fixture");
        fs::create_dir_all(source_root.join("plugin")).fixture("create fixture");
        fs::write(source_root.join("plugin").join("My.asi"), b"asi").fixture("write fixture");
        fs::create_dir_all(source_root.join("script")).fixture("create fixture");
        fs::write(source_root.join("script").join("My.net.dll"), b"dll")
            .fixture("write fixture");
        fs::write(
            source_root.join("files").join("commandline.txt"),
            b"-norestrictions",
        )
        .fixture("write fixture");
        fs::write(source_root.join("files").join("GTAIV.exe"), b"exe")
            .fixture("write fixture");
        let config_dir = state.join("mods").join("iv");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"iv","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":".","kind":"direct","enabled":true,"optional":false}},{{"source":"plugin","target":"plugins","kind":"asi","enabled":true,"optional":false}},{{"source":"script","target":"scripts","kind":"scripts","enabled":true,"optional":false}}]}}"#,
                source_root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"iv","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let warnings = collect_gta_iv_warnings(&root, "p").fixture("warnings");
        assert!(warnings.iter().any(|line| line.contains("commandline.txt")));
        assert!(warnings.iter().any(|line| line.contains("GTAIV.exe")));
        assert!(warnings.iter().any(|line| line.contains("ASI loader")));
        assert!(warnings
            .iter()
            .any(|line| line.contains("ScriptHookDotNet")));
        assert!(!warnings
            .iter()
            .any(|line| line.contains("wholesale")));

        // Two proxy loaders can double-load plugins.
        fs::write(root.join("dinput8.dll"), b"dll").fixture("write fixture");
        fs::write(root.join("dsound.dll"), b"dll").fixture("write fixture");
        let duplicated = collect_gta_iv_warnings(&root, "p").fixture("warnings");
        assert!(duplicated.iter().any(|line| line.contains("load twice")));

        // An adopted identity root already contains update.rpf; it copies
        // nothing, so it must not raise the wholesale-replacement warning.
        fs::create_dir_all(root.join("update")).fixture("create fixture");
        fs::write(root.join("update").join("update.rpf"), b"rpf").fixture("write fixture");
        let adopted_dir = state.join("mods").join("adopted");
        fs::create_dir_all(&adopted_dir).fixture("create fixture");
        let adopted_config = adopted_dir.join("mod.json");
        fs::write(
            &adopted_config,
            format!(
                r#"{{"version":1,"id":"adopted","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":"update","kind":"direct_managed","enabled":true,"optional":false}}]}}"#,
                root.join("update").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"iv","enabled":true,"load_order":100,"config":"{}"}},{{"id":"adopted","enabled":true,"load_order":110,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\"),
                adopted_config.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let adopted_warnings = collect_gta_iv_warnings(&root, "p").fixture("warnings");
        assert!(!adopted_warnings
            .iter()
            .any(|line| line.contains("wholesale")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
