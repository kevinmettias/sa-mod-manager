
    #[test]
    fn an_unchanged_automatic_snapshot_is_reused()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-reuse-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let saves = root.join("saves");
        fs::create_dir_all(&saves).expect("create fixture");
        fs::write(saves.join("GTASAsf1.b"), b"one").expect("write save");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(saves.clone()),
            backup_dir: root.join("backups"),
            retention: SAMPLE_DEFAULT_RETENTION,
        };
        let first = snapshot_saves(&root, "p", &policy, "launch")
            .expect("snapshot")
            .expect("a snapshot");
        let second = snapshot_saves(&root, "p", &policy, "launch")
            .expect("snapshot")
            .expect("a snapshot");
        assert_eq!(
            first.id, second.id,
            "unchanged saves reuse the latest automatic snapshot"
        );
        let directories = fs::read_dir(&policy.backup_dir)
            .expect("read backups")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_dir())
            .count();
        assert_eq!(directories, 1, "no duplicate snapshot directory is created");
        fs::write(saves.join("GTASAsf1.b"), b"two").expect("write save");
        let third = snapshot_saves(&root, "p", &policy, "prepare-run")
            .expect("snapshot")
            .expect("a snapshot");
        assert_ne!(third.id, first.id, "changed saves take a new snapshot");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
