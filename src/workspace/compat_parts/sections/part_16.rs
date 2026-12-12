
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
        for (dir, name, bytes) in [
            ("files", "Root.asi", b"asi".as_slice()),
            ("files", "commandline.txt", b"-novsync".as_slice()),
            ("script", "My.net.dll", b"dll".as_slice()),
            ("upd", "update.rpf", b"rpf".as_slice()),
        ]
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
