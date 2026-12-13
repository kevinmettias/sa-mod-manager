
    #[test]
    fn restore_refuses_newer_saves_and_records_safety_snapshot()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-restore-{}-{}",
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
            backup_dir: backup_root.clone(),
            retention: SAMPLE_DEFAULT_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .fixture("snapshot")
            .fixture("a snapshot exists");
        std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS)); // flakiness: allow: the sleep makes the snapshot's modification time differ; the assertion reads that timestamp
        fs::write(&save, b"newer").fixture("write newer save");

        let refused = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Unforced)
            .expect_err("newer save is protected");
        assert!(refused.to_string().contains("newer"));

        let restored = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced)
            .fixture("forced restore");
        assert_eq!(restored.restored, 1);
        assert!(restored.safety_snapshot.is_some());
        assert_eq!(fs::read(&save).fixture("read restored"), b"original");
        assert!(state_directory(&root).join("provenance").join("restores.jsonl").is_file());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
