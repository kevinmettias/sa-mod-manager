
    #[test]
    fn damaged_snapshot_is_refused_before_overwriting()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-damaged-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let backup_root = root.join("backups");
        fs::create_dir_all(&save_root).fixture("create fixture");
        let save = save_root.join("GTASAsf1.b");
        fs::write(&save, b"original").fixture("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: backup_root,
            retention: SAMPLE_DEFAULT_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .fixture("snapshot")
            .fixture("a snapshot exists");
        let stored = PathBuf::from(&snapshot.directory).join("GTASAsf1.b");
        fs::write(&stored, b"tampered").fixture("tamper fixture");
        fs::write(&save, b"live").fixture("write live");

        let err = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced)
            .expect_err("damaged snapshot is refused")
            .to_string();
        assert!(err.contains("damaged"));
        assert_eq!(fs::read(&save).fixture("read live"), b"live");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
