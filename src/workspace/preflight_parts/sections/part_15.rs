
    #[test]
    fn single_player_warning_names_the_verified_or_missing_offline_launch()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-preflight-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let mut profile = ProfileJson {
            name: "sp".to_string(),
            ..Default::default()
        };
        profile.extra.insert(
            "online_policy".to_string(),
            serde_json::json!("single-player"),
        );

        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let mut outcome = PreflightOutcome::default();
        push_online_policy_warning(&mut outcome, &root, &profile);
        assert!(
            outcome
                .warnings
                .iter()
                .any(|warning| warning.contains("refused") && warning.contains("single-player")),
            "{:?}",
            outcome.warnings
        );

        fs::remove_file(root.join("GTAIV.exe")).expect("remove fixture");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        let mut outcome = PreflightOutcome::default();
        push_online_policy_warning(&mut outcome, &root, &profile);
        assert!(
            outcome
                .warnings
                .iter()
                .any(|warning| warning.contains("-scofflineonly")),
            "{:?}",
            outcome.warnings
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
