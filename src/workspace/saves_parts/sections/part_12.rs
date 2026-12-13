
    #[test]
    fn snapshots_are_copied_and_pruned_to_retention()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-snap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let backup_root = root.join("backups");
        fs::create_dir_all(&save_root).expect("the test fixture is created before this assertion reads it");
        fs::write(save_root.join("GTASAsf1.b"), b"slot one")
            .expect("the test fixture is created before this assertion reads it");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: backup_root.clone(),
            retention: 1,
        };

        let first = snapshot_saves(&root, "default", &policy, "test")
            .expect("snapshot the fixture")
            .expect("a snapshot is expected");
        assert_eq!(first.files.len(), 1);
        assert!(PathBuf::from(&first.directory).join("snapshot.json").exists());
        std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS)); // flakiness: allow: the sleep makes the snapshot's modification time differ; the assertion reads that timestamp
        let second = snapshot_saves(&root, "default", &policy, "test")
            .expect("snapshot again")
            .expect("a snapshot is expected");
        assert_ne!(first.id, second.id);
        assert!(!PathBuf::from(&first.directory).exists(), "retention keeps the newest");
        assert!(PathBuf::from(&second.directory).exists());
        let listed = list_save_snapshots(&backup_root);
        assert_eq!(listed.len(), 1, "retention leaves one snapshot to list");
        assert_eq!(listed[0].id, second.id);

        fs::remove_dir_all(&root).expect("remove the test fixture");
    }
