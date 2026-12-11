
    #[test]
    fn record_current_saves_makes_manual_launches_answerable()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-record-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        fs::create_dir_all(&save_root).expect("create fixture");
        fs::write(save_root.join("GTASAsf2.b"), b"save").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Off,
            save_root: Some(save_root),
            backup_dir: root.join("backups"),
            retention: 1,
        };
        let recorded = record_current_saves(&root, "manual-profile", &policy)
            .expect("record saves");
        assert_eq!(recorded, 1);
        let record = profile_for_save(&root, "GTASAsf2.b").expect("record is found");
        assert_eq!(record.profile, "manual-profile");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
