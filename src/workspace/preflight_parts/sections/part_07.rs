
    #[test]
    fn risky_shape_blocks_and_force_records_an_override()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mod_dir = state.join("mods").join("risky");
        let profile_dir = state.join("profiles");
        fs::create_dir_all(&mod_dir).expect("create fixture");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let config_path = mod_dir.join("mod.json");
        fs::write(
            &config_path,
            r#"{"version":1,"id":"risky","package":"x","shape":"direct-game-tree","review":"needs-review","install_roots":[]}"#,
        )
        .expect("write fixture");
        fs::write(
            profile_dir.join("risky.json"),
            format!(
                r#"{{"version":1,"name":"risky","game_root":"{}","mods":[{{"id":"risky","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                root.display().to_string().replace('\\', "\\\\"),
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let blocked = preflight_profile(&root, "risky", ForceMode::Unforced).expect("preflight runs");
        assert!(blocked.is_blocked());
        assert_eq!(blocked.blockers.len(), 1);

        let forced = preflight_profile(&root, "risky", ForceMode::Forced).expect("preflight runs");
        assert!(!forced.is_blocked());
        assert_eq!(forced.overrides.len(), 1);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
