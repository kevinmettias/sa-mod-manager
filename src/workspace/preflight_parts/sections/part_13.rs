
    #[test]
    fn winner_naming_a_missing_mod_warns_without_blocking_the_run()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mod_dir = state.join("mods").join("a");
        let profile_dir = state.join("profiles");
        fs::create_dir_all(&mod_dir).expect("create fixture");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let config_path = mod_dir.join("mod.json");
        fs::write(
            &config_path,
            r#"{"version":1,"id":"a","package":"a","install_roots":[]}"#,
        )
        .expect("write fixture");
        fs::write(
            profile_dir.join("w.json"),
            format!(
                r#"{{"version":1,"name":"w","game_root":"{}","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}}],"winners":{{"modloader/a.dat":"missing"}}}}"#,
                root.display().to_string().replace('\\', "\\\\"),
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        // A run lets a winner decide only among a file's providers, so a rule
        // naming a missing mod decides nothing: the file goes by load order.
        // That is worth a warning (a typo, a stale rule), not a blocked run.
        let report = preflight_profile(&root, "w", ForceMode::Unforced).expect("preflight runs");
        assert!(!report.is_blocked(), "{:?}", report.blockers);
        assert!(report
            .warnings
            .iter()
            .any(|line| line.contains("winner") && line.contains("missing")));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
