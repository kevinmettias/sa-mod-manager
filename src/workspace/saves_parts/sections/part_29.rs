
    #[test]
    fn pruning_never_removes_a_directory_that_is_not_a_snapshot()
    {
        // The backup directory is user-configurable (config, environment,
        // --save-backup-dir, a profile policy); it can hold the user's own
        // folders, which carry no snapshot manifest.
        let SnapshotFixture { root, saves: _saves, policy } = snapshot_fixture("foreign", 1);
        let own = policy.backup_dir.join("my-manual-backups");
        fs::create_dir_all(&own).fixture("create user folder");
        fs::write(own.join("GTASAsf1.b"), b"hand copied").fixture("write user file");

        snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");
        snapshot_saves(&root, "p", &policy, "test").fixture("snapshot").fixture("a snapshot");

        assert_eq!(
            fs::read(own.join("GTASAsf1.b")).fixture("the user's folder survives pruning"),
            b"hand copied"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
