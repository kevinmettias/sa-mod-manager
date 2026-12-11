
    #[test]
    fn manual_step_warning_names_alternatives_and_option_steps()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-steps-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mod_dir = state.join("mods").join("choices");
        let profiles = state.join("profiles");
        fs::create_dir_all(&mod_dir).expect("create fixture");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let config = serde_json::json!({
            "version": 1,
            "id": "choices",
            "package": "x",
            "shape": "root-asi",
            "review": "auto",
            "install_roots": [],
            "available_options": ["Traffic"],
            "manual_payloads": [
                {
                    "path": "Traffic/A Version.oiv",
                    "tool": "OpenIV",
                    "reason": "",
                    "choice_group": "traffic"
                },
                {
                    "path": "Traffic/B Version.oiv",
                    "tool": "OpenIV",
                    "reason": "",
                    "choice_group": "traffic"
                }
            ]
        });
        let config_path = mod_dir.join("mod.json");
        fs::write(&config_path, config.to_string()).expect("write fixture");
        let profile = serde_json::json!({
            "version": 1,
            "name": "choices",
            "game_root": root.display().to_string(),
            "mods": [{
                "id": "choices",
                "enabled": true,
                "load_order": SAMPLE_LOAD_ORDER,
                "config": config_path.display().to_string()
            }]
        });
        fs::write(profiles.join("choices.json"), profile.to_string()).expect("write fixture");

        let report = preflight_profile(&root, "choices", ForceMode::Unforced).expect("preflight runs");
        let warning = report
            .warnings
            .iter()
            .find(|warning| warning.contains("manual step(s)"))
            .expect("manual steps are warned about");
        assert!(warning.contains("alternative installers"), "{warning}");
        assert!(warning.contains("option-folder steps"), "{warning}");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
