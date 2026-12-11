
    #[test]
    fn enabled_mod_with_a_missing_config_blocks_before_copying()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-config-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profile_dir = state.join("profiles");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let missing = state.join("mods").join("gone").join("mod.json");
        fs::write(
            profile_dir.join("m.json"),
            format!(
                r#"{{"version":1,"name":"m","game_root":"{}","mods":[{{"id":"gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                root.display().to_string().replace('\\', "\\\\"),
                missing.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let outcome = preflight_profile(&root, "m", ForceMode::Unforced).expect("preflight runs");
        assert!(outcome.is_blocked());
        assert!(outcome
            .blockers
            .iter()
            .any(|line| line.contains("no readable mod.json") && line.contains("gone")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
