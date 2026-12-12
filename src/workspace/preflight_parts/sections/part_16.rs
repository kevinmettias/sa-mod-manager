
    #[test]
    fn bootstrap_roots_point_at_the_plan_and_install_commands()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-bootstrap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("source").join("framework")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("source").join("framework").join("d3d9.dll"), b"proxy")
            .fixture("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"framework","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                root.join("source").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: std::collections::BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        let warning = report
            .warnings
            .iter()
            .find(|warning| warning.contains("bootstrap root(s)"))
            .fixture("bootstrap roots are warned about");
        assert!(warning.contains("bootstrap-plan p"), "{warning}");
        assert!(warning.contains("bootstrap-install m"), "{warning}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
