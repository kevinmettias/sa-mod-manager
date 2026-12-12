    #[test]
    fn a_relative_save_folder_is_kept_as_the_folder_it_names_now()
    {
        // `profile-saves --save-root saves` stored the folder as typed, and a
        // run's `--save-root saves` reached its snapshot record as typed. Read
        // from any other working folder they named another folder: a run
        // snapshotted the wrong one (usually none, so the profile's saves went
        // without a backup) and a restore wrote the saves somewhere else.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-relative-save-policy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        write_profile_json(
            &root,
            &ProfileJson {
                name: "p".to_string(),
                ..Default::default()
            },
        )
        .fixture("write profile");
        let here = env::current_dir().fixture("the working folder");
        let overrides = SavePolicyOverrides {
            mode: Some(SaveBackupMode::Snapshot),
            save_root: Some(PathBuf::from("relative saves")),
            backup_dir: Some(PathBuf::from("relative backups")),
            retention: None,
        };

        set_profile_save_policy(&root, "p", &overrides).fixture("set policy");
        let profile = load_profile_for_edit(&root, "p").fixture("read profile");
        let policy = profile.extra.get("save_policy").fixture("save policy stored");
        let stored = |key: &str| policy.get(key).and_then(serde_json::Value::as_str).map(PathBuf::from);
        assert_eq!(stored("save_root"), Some(here.join("relative saves")));
        assert_eq!(stored("backup_dir"), Some(here.join("relative backups")));

        let resolved = resolve_save_policy(&root, "p", &overrides);
        assert_eq!(resolved.save_root, Some(here.join("relative saves")));
        assert_eq!(resolved.backup_dir, here.join("relative backups"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
