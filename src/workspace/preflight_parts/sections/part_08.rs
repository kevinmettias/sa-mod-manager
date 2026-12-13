

    #[test]
    fn conflicting_mods_are_reported_before_a_run()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-conflict-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let mut configs = Vec::new();
        for id in conflicting_mods_are_reported_before_a_run_cases()
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("files")).expect("create fixture");
            fs::write(source.join("files").join("same.cs"), id.as_bytes()).expect("write fixture");
            let config_dir = state.join("mods").join(id);
            fs::create_dir_all(&config_dir).expect("create fixture");
            let config_path = config_dir.join("mod.json");
            fs::write(
                &config_path,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                    source.display().to_string().replace('\\', "\\\\")
                ),
            )
            .expect("write fixture");
            configs.push(config_path);
        }
        fs::write(
            profiles.join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
                configs[0].display().to_string().replace('\\', "\\\\"),
                configs[1].display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).expect("preflight runs");
        assert!(outcome
            .warnings
            .iter()
            .any(|line| line.contains("shared by more than one mod") && line.contains("same.cs")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }


    /// Cases for `conflicting_mods_are_reported_before_a_run`, declared apart from the logic that reads them.
    fn conflicting_mods_are_reported_before_a_run_cases() -> Vec<&'static str>
    {
        return vec!["a", "b"];
    }