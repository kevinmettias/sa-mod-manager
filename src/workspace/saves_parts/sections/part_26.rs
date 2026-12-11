
    #[test]
    fn profile_save_policy_round_trips_and_clears()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-save-policy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        write_profile_json(
            &root,
            &ProfileJson {
                name: "p".to_string(),
                ..Default::default()
            },
        )
        .expect("write profile");
        let overrides = SavePolicyOverrides {
            mode: Some(SaveBackupMode::Prompt),
            save_root: Some(PathBuf::from("S:/Saves")),
            backup_dir: Some(PathBuf::from("B:/Backups")),
            retention: Some(SAMPLE_SMALL_RETENTION),
        };
        set_profile_save_policy(&root, "p", &overrides).expect("set policy");
        let profile = load_profile_for_edit(&root, "p").expect("read profile");
        let policy = profile
            .extra
            .get("save_policy")
            .expect("save policy stored");
        assert_eq!(
            policy.get("mode").and_then(serde_json::Value::as_str),
            Some("prompt")
        );
        assert_eq!(
            policy.get("retention").and_then(serde_json::Value::as_u64),
            Some(SAMPLE_SMALL_RETENTION_U64)
        );
        set_profile_save_policy(&root, "p", &SavePolicyOverrides::default()).expect("clear");
        assert!(!load_profile_for_edit(&root, "p")
            .expect("read profile")
            .extra
            .contains_key("save_policy"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
